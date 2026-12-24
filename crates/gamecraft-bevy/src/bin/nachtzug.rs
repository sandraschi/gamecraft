//! `gamecraft-bevy-nachtzug`: run twenty nights of trains across Austria and its
//! neighbours.
//!
//! ```text
//! cargo run --profile play -p gamecraft-bevy --features render --bin gamecraft-bevy-nachtzug
//!     --autoplay       build the solver's loops and run each night (or GAMECRAFT_AUTOPLAY=1)
//!     --exit-on-win    close shortly after the last night (or a lost one in autoplay)
//!     --night N        start at night N (1-20)
//!     --pace S         seconds per minute of the night (default 0.25)
//!     --tour DIR       save a picture of every night halfway through
//!     --clumsy P:SEED  watch Klabautermann play badly (masher, leaner, impatient, dreamer)
//!     --clumsy-seconds N  how long before a sober player takes over (default 60)
//! ```
//!
//! Before each night: Left and Right pick a line point, Space builds a passing loop
//! there (or removes it), Enter starts the night. While it runs, + and - change the
//! pace. Every train must arrive within its slack, and no two trains may block each
//! other for good. The title bar shows the clock, the loops and the solver's par.

#![allow(clippy::needless_pass_by_value)]

use bevy::input::gamepad::GamepadButton as Pad;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use gamecraft_bevy::audio::{self, NachtzugAudioPlugin};
use gamecraft_bevy::hud::HudPlugin;
use gamecraft_bevy::klabautermann::{Game, KlabautermannPlugin};
use gamecraft_bevy::map::MapPlugin;
use gamecraft_bevy::nachtzug::{Dispatch, NachtzugLogicPlugin, Phase};
use gamecraft_bevy::pad::{PadMap, PadPlugin};
use gamecraft_bevy::render_nachtzug::NachtzugRenderPlugin;

/// Where `--tour` saves, and which nights it has pictured.
#[derive(Resource, Debug, Clone)]
struct Tour {
    dir: String,
    taken: Vec<usize>,
}

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let autoplay = args.iter().any(|a| a == "--autoplay")
        || std::env::var("GAMECRAFT_AUTOPLAY").is_ok_and(|v| v == "1");
    let exit_on_win = args.iter().any(|a| a == "--exit-on-win");
    let start = arg_value(&args, "--night")
        .and_then(|v| v.parse::<usize>().ok())
        .map_or(0, |n| n.saturating_sub(1));
    let pace = arg_value(&args, "--pace")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(0.25);
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Nachtzug".into(),
            resolution: (1280, 800).into(),
            ..default()
        }),
        ..default()
    }))
    .add_plugins(NachtzugLogicPlugin {
        autoplay,
        start,
        pace,
    })
    .add_plugins(NachtzugRenderPlugin)
    .add_plugins(HudPlugin)
    .add_plugins(MapPlugin)
    .add_plugins(PadPlugin(PadMap::arrows(
        &[
            (Pad::South, KeyCode::Space),
            (Pad::Start, KeyCode::Enter),
            (Pad::LeftTrigger, KeyCode::Minus),
            (Pad::RightTrigger, KeyCode::Equal),
            (Pad::LeftThumb, KeyCode::KeyM),
            (Pad::Select, KeyCode::F1),
        ],
        true,
    )));
    match KlabautermannPlugin::from_args(&args, Game::Nachtzug, start) {
        Ok(Some(clumsy)) if !autoplay => {
            app.add_plugins(clumsy);
        }
        Ok(_) => {}
        Err(why) => {
            eprintln!("{why}");
            std::process::exit(2);
        }
    }
    if let Some(dir) = arg_value(&args, "--tour") {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("cannot create {dir}: {e}");
            std::process::exit(2);
        }
        app.insert_resource(Tour {
            dir,
            taken: Vec::new(),
        })
        .add_systems(Update, tour);
    }
    if !audio::muted(&args) {
        app.add_plugins(NachtzugAudioPlugin);
    }
    if exit_on_win {
        app.add_systems(Update, finish);
    }
    app.run();
}

/// Picture each night once most of its trains are out on the line.
fn tour(mut commands: Commands, d: Res<Dispatch>, mut tour: ResMut<Tour>) {
    if d.phase != Phase::Running || tour.taken.contains(&d.index) {
        return;
    }
    let first = d
        .level()
        .services
        .iter()
        .map(|s| s.depart)
        .max()
        .unwrap_or(0);
    if d.night.minute < first + 15 {
        return;
    }
    tour.taken.push(d.index);
    let path = format!("{}/night-{:02}.png", tour.dir, d.index + 1);
    println!("tour: {path}");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}

/// Close a moment after the last night is won, or after autoplay loses one.
fn finish(
    d: Res<Dispatch>,
    time: Res<Time>,
    mut since: Local<Option<f32>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !(d.won || d.failed) {
        return;
    }
    let t0 = *since.get_or_insert(time.elapsed_secs());
    if time.elapsed_secs() - t0 > 1.5 {
        exit.write(if d.won {
            AppExit::Success
        } else {
            AppExit::error()
        });
    }
}
