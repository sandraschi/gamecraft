//! `gamecraft-bevy-uhrwerk`: climb a baroque clocktower, twenty floors of clockwork.
//!
//! ```text
//! cargo run --profile play -p gamecraft-bevy --features render --bin gamecraft-bevy-uhrwerk
//!     --autoplay       climb with the solver's fewest-tick answers (or GAMECRAFT_AUTOPLAY=1)
//!     --exit-on-win    close shortly after the last floor (for gates and demos)
//!     --floor N        start on floor N (1-20)
//!     --pace S         seconds per tick of the tower clock (default 0.5)
//!     --tour DIR       with --autoplay: save a picture of every fourth floor into DIR
//!     --clumsy P:SEED  watch Klabautermann play badly (masher, leaner, impatient, dreamer)
//!     --clumsy-seconds N  how long before a sober player takes over (default 60)
//! ```
//!
//! The clock ticks on its own; the last key decides the apprentice's next tick.
//! Arrows or WASD step. Tab picks a mechanism, H holds it still (or lets it go),
//! R runs it backwards where the floor allows. Space stops the clock, Enter runs
//! one tick while it is stopped, Backspace winds it back a tick. A step that would
//! drop you into the shaft is never taken: the clock stops and unwinds.

#![allow(clippy::needless_pass_by_value)]

use bevy::input::gamepad::GamepadButton as Pad;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use gamecraft_bevy::audio::{self, UhrwerkAudioPlugin};
use gamecraft_bevy::hud::HudPlugin;
use gamecraft_bevy::klabautermann::{Game, KlabautermannPlugin};
use gamecraft_bevy::map::MapPlugin;
use gamecraft_bevy::pad::{PadMap, PadPlugin};
use gamecraft_bevy::render_uhrwerk::UhrwerkRenderPlugin;
use gamecraft_bevy::uhrwerk::{Climb, UhrwerkLogicPlugin, TICK_SECONDS};

/// Where `--tour` saves, and which floors it has pictured.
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
    let start_floor = arg_value(&args, "--floor")
        .and_then(|v| v.parse::<usize>().ok())
        .map_or(0, |n| n.saturating_sub(1));
    let pace = arg_value(&args, "--pace")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(TICK_SECONDS);
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Uhrwerk".into(),
            resolution: (1280, 800).into(),
            ..default()
        }),
        ..default()
    }))
    .add_plugins(UhrwerkLogicPlugin {
        autoplay,
        start_floor,
        tick_seconds: pace,
    })
    .add_plugins(UhrwerkRenderPlugin)
    .add_plugins(HudPlugin)
    .add_plugins(MapPlugin)
    .add_plugins(PadPlugin(PadMap::arrows(
        &[
            (Pad::South, KeyCode::Enter),
            (Pad::East, KeyCode::Backspace),
            (Pad::West, KeyCode::KeyH),
            (Pad::North, KeyCode::KeyR),
            (Pad::Start, KeyCode::Space),
            (Pad::LeftTrigger, KeyCode::Tab),
            (Pad::RightTrigger, KeyCode::Tab),
            (Pad::LeftThumb, KeyCode::KeyM),
            (Pad::Select, KeyCode::F1),
        ],
        true,
    )));
    match KlabautermannPlugin::from_args(&args, Game::Uhrwerk, start_floor) {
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
        app.add_plugins(UhrwerkAudioPlugin);
    }
    if exit_on_win {
        app.add_systems(Update, after_win);
    }
    app.run();
}

/// Partway through every fourth floor (and the last), take a picture; never in the first
/// seconds, while the GPU is still compiling pipelines and frames come out black.
fn tour(mut commands: Commands, time: Res<Time>, climb: Res<Climb>, mut tour: ResMut<Tour>) {
    let floor = climb.floor;
    let wanted = floor.is_multiple_of(4) || floor == 19;
    if !wanted || tour.taken.contains(&floor) || climb.ticks < 6 || time.elapsed_secs() < 4.0 {
        return;
    }
    tour.taken.push(floor);
    let path = format!("{}/floor-{:02}.png", tour.dir, floor + 1);
    println!("tour: {path}");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}

/// After the last floor: a moment to look, then close.
fn after_win(
    climb: Res<Climb>,
    time: Res<Time>,
    mut since: Local<Option<f32>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !climb.won {
        return;
    }
    let t0 = *since.get_or_insert(time.elapsed_secs());
    if time.elapsed_secs() - t0 > 1.5 {
        exit.write(AppExit::Success);
    }
}
