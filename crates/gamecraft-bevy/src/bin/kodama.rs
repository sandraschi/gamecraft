//! `gamecraft-bevy-kodama`: wake the shrines of sixteen valleys through four seasons.
//!
//! ```text
//! cargo run --profile play -p gamecraft-bevy --features render --bin gamecraft-bevy-kodama
//!     --autoplay       the scripted spirit plays (or GAMECRAFT_AUTOPLAY=1)
//!     --exit-on-win    close shortly after the last valley (or a lost one in autoplay)
//!     --valley N       start at valley N (1-16)
//!     --speed S        sim steps per 60th of a second (default 1; gates use more)
//!     --count N        creatures per valley (default: the season's full number)
//!     --tour DIR       save a picture of every valley as its last shrine wakes
//!     --clumsy P:SEED  watch Klabautermann play badly (masher, leaner, impatient, dreamer)
//!     --clumsy-seconds N  how long before a sober player takes over (default 60)
//! ```
//!
//! You are the kodama, a small forest spirit. Arrows or WASD move it; 1 sets a lantern,
//! 2 a wind charm blowing the way you last moved, 3 an oni mask; X picks the nearest
//! charm up; C shows the whole valley. A shrine wakes when enough creatures gather in
//! it for a moment (fireflies must also flash together, cranes count only in pairs).

#![allow(clippy::needless_pass_by_value)]

use bevy::input::gamepad::GamepadButton as Pad;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use gamecraft_bevy::audio::{self, KodamaAudioPlugin};
use gamecraft_bevy::hud::HudPlugin;
use gamecraft_bevy::klabautermann::{Game, KlabautermannPlugin};
use gamecraft_bevy::kodama::{KodamaLogicPlugin, Valley};
use gamecraft_bevy::map::MapPlugin;
use gamecraft_bevy::pad::{PadMap, PadPlugin};
use gamecraft_bevy::render_kodama::KodamaRenderPlugin;

/// Where `--tour` saves, and which valleys it has pictured.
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
    let start = arg_value(&args, "--valley")
        .and_then(|v| v.parse::<usize>().ok())
        .map_or(0, |n| n.saturating_sub(1));
    let speed = arg_value(&args, "--speed")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1);
    let count = arg_value(&args, "--count").and_then(|v| v.parse::<usize>().ok());
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Kodama".into(),
            resolution: (1280, 800).into(),
            ..default()
        }),
        ..default()
    }))
    .add_plugins(KodamaLogicPlugin {
        autoplay,
        start,
        speed,
        count,
    })
    .add_plugins(KodamaRenderPlugin)
    .add_plugins(HudPlugin)
    .add_plugins(MapPlugin)
    .add_plugins(PadPlugin(PadMap::arrows(
        &[
            (Pad::South, KeyCode::Digit1),
            (Pad::West, KeyCode::Digit2),
            (Pad::North, KeyCode::Digit3),
            (Pad::East, KeyCode::KeyX),
            (Pad::LeftThumb, KeyCode::KeyM),
            (Pad::Select, KeyCode::KeyC),
            (Pad::Start, KeyCode::F1),
        ],
        false,
    )));
    match KlabautermannPlugin::from_args(&args, Game::Kodama, start) {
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
        app.add_plugins(KodamaAudioPlugin);
    }
    if exit_on_win {
        app.add_systems(Update, finish);
    }
    app.run();
}

/// Picture each valley shortly after its last shrine wakes (the glow is up by then).
fn tour(mut commands: Commands, valley: Res<Valley>, mut tour: ResMut<Tour>) {
    let i = valley.index;
    let g = &valley.garden;
    // fireflies: wait for a flash (the swarm flashes together by then)
    let flashing = g.level.season != gamecraft_sim::kodama::Season::Summer
        || (0..g.px.len()).filter(|&i| g.lit(i)).count() * 3 > g.px.len();
    let ready = valley
        .ended_for
        .is_some_and(|t| t > 2.2 || (t > 0.8 && flashing))
        && g.stats().won;
    if !ready || tour.taken.contains(&i) {
        return;
    }
    tour.taken.push(i);
    let path = format!("{}/valley-{:02}.png", tour.dir, i + 1);
    println!("tour: {path}");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}

/// Close a moment after the campaign is won, or after autoplay loses a valley.
fn finish(
    valley: Res<Valley>,
    time: Res<Time>,
    mut since: Local<Option<f32>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !(valley.won || valley.failed) {
        return;
    }
    let t0 = *since.get_or_insert(time.elapsed_secs());
    if time.elapsed_secs() - t0 > 1.5 {
        exit.write(if valley.won {
            AppExit::Success
        } else {
            AppExit::error()
        });
    }
}
