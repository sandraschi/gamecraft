//! `gamecraft-bevy-railway`: a two-level toy railway with a working timetable.
//!
//! ```text
//! cargo run --profile play -p gamecraft-bevy --features render --bin gamecraft-bevy-railway
//!     --gate          run the whole day headless first; print the verdict, exit 1 on failure
//!     --exit-on-win   with --gate: stop after the verdict, open no window
//!     --tour DIR      scripted camera tour: save PNGs into DIR, then close
//!     --speed N       start N times faster than real time (default 1)
//!     --uncapped      no vsync; with --tour, hold each shot longer and print its frame time
//! ```
//!
//! Sparky, a steam tank engine, stops in the passing loops at Talheim (below) and
//! Bergblick (above); the bullet overtakes it there. Two helices join the levels. The
//! interlocking keeps the trains apart; the timetable keeps them on time.
//!
//! Keys: Up/Down (or W/S) zoom from the whole table to a platform, Left/Right orbit or
//! look around, Tab next platform, F follow the next train in, +/- speed, Space pause,
//! N day/night, V scenic views, Home whole table.

#![allow(clippy::needless_pass_by_value)]

use bevy::input::gamepad::GamepadButton as Pad;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::PresentMode;
use gamecraft_bevy::audio::{self, RailwayAudioPlugin};
use gamecraft_bevy::pad::{PadMap, PadPlugin};
use gamecraft_bevy::railway::{
    prove_a_day, Clockwork, RailWorld, RailwayLogicPlugin, LOSS_MARKER, TPS, WIN_MARKER,
};
use gamecraft_bevy::render_railway::{CamRig, RailwayRenderPlugin};
use gamecraft_sim::rail::Rail;

/// One scripted picture.
#[derive(Debug, Clone, Copy)]
struct Shot {
    name: &'static str,
    /// Railway second to take it at.
    at: u32,
    zoom: f32,
    platform: usize,
    yaw: f32,
    /// Stand at this scenic view instead.
    view: Option<usize>,
}

/// The tour, in order of railway time: the scenic views in morning light, the whole table,
/// above Talheim, the bullet coming in, the village street, and then the night.
const SHOTS: [Shot; 11] = [
    Shot {
        name: "7-stone-bridge",
        at: 20,
        zoom: 0.0,
        platform: 0,
        yaw: 0.35,
        view: Some(1),
    },
    Shot {
        name: "8-village-roofs",
        at: 24,
        zoom: 0.0,
        platform: 0,
        yaw: 0.35,
        view: Some(2),
    },
    Shot {
        name: "9-castle-hill",
        at: 30,
        zoom: 0.0,
        platform: 0,
        yaw: 0.35,
        view: Some(3),
    },
    Shot {
        name: "1-table",
        at: 60,
        zoom: 1.0,
        platform: 0,
        yaw: 0.35,
        view: None,
    },
    Shot {
        name: "2-above-talheim",
        at: 150,
        zoom: 0.5,
        platform: 0,
        yaw: 0.35,
        view: None,
    },
    Shot {
        name: "3-platform-day",
        at: 216,
        zoom: 0.0,
        platform: 0,
        yaw: 0.35,
        view: None,
    },
    Shot {
        name: "6-village-street",
        at: 218,
        zoom: 0.0,
        platform: 0,
        yaw: 0.35,
        view: Some(0),
    },
    Shot {
        name: "4-platform-night",
        at: 456,
        zoom: 0.0,
        platform: 0,
        yaw: 0.35,
        view: None,
    },
    Shot {
        name: "5-table-night",
        at: 500,
        zoom: 1.0,
        platform: 0,
        yaw: -0.5,
        view: None,
    },
    Shot {
        name: "10-village-night",
        at: 502,
        zoom: 0.0,
        platform: 0,
        yaw: 0.35,
        view: Some(0),
    },
    Shot {
        name: "11-roofs-night",
        at: 504,
        zoom: 0.0,
        platform: 0,
        yaw: 0.35,
        view: Some(2),
    },
];

#[derive(Resource, Debug, Clone)]
struct Tour {
    dir: String,
    next: usize,
    frames: u32,
    /// Rendered frames and seconds while holding still for shots, for the fps line.
    held_frames: u32,
    held_secs: f32,
    /// Frames to hold each shot; longer when measuring without vsync.
    hold: u32,
    /// Frame times of the current shot in seconds, kept only without vsync.
    times: Vec<f32>,
    uncapped: bool,
}

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rail = match Rail::toy_default(TPS) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("layout rejected: {e}");
            std::process::exit(2);
        }
    };
    if args.iter().any(|a| a == "--gate") {
        match prove_a_day(&rail) {
            Ok(summary) => println!("{WIN_MARKER} (24 h: {summary})"),
            Err(why) => {
                println!("{LOSS_MARKER} ({why})");
                std::process::exit(1);
            }
        }
        if args.iter().any(|a| a == "--exit-on-win") {
            return;
        }
    }
    let speed = arg_value(&args, "--speed")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1);
    let uncapped = args.iter().any(|a| a == "--uncapped");
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Toy railway (Bevy)".into(),
            present_mode: if uncapped {
                PresentMode::AutoNoVsync
            } else {
                PresentMode::default()
            },
            ..default()
        }),
        ..default()
    }))
    .add_plugins(RailwayLogicPlugin { rail, speed })
    .add_plugins(RailwayRenderPlugin)
    .add_plugins(PadPlugin(PadMap::arrows(
        &[
            (Pad::South, KeyCode::Space),
            (Pad::West, KeyCode::KeyN),
            (Pad::North, KeyCode::Tab),
            (Pad::East, KeyCode::KeyF),
            (Pad::Select, KeyCode::Home),
            (Pad::LeftTrigger, KeyCode::Minus),
            (Pad::RightTrigger, KeyCode::Equal),
        ],
        false,
    )));
    if let Some(dir) = arg_value(&args, "--tour") {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("cannot create {dir}: {e}");
            std::process::exit(2);
        }
        app.insert_resource(Tour {
            dir,
            next: 0,
            frames: 0,
            held_frames: 0,
            held_secs: 0.0,
            hold: if uncapped { 600 } else { 55 },
            times: Vec::new(),
            uncapped,
        })
        .add_systems(Update, tour);
    }
    if !audio::muted(&args) {
        app.add_plugins(RailwayAudioPlugin);
    }
    app.run();
}

/// Fast-forward to each shot, freeze the railway, put the camera there, let the
/// post-processing settle, save the picture, move on; close after the last one.
#[allow(clippy::too_many_arguments)]
fn tour(
    mut commands: Commands,
    time: Res<Time>,
    mut tour: ResMut<Tour>,
    world: Res<RailWorld>,
    mut clock: ResMut<Clockwork>,
    mut rig: ResMut<CamRig>,
    mut exit: MessageWriter<AppExit>,
    drawn: Query<(), With<Mesh3d>>,
    meshes: Res<Assets<Mesh>>,
) {
    let Some(shot) = SHOTS.get(tour.next).copied() else {
        tour.frames += 1;
        if tour.frames > 30 {
            let fps = f32::from(u16::try_from(tour.held_frames).unwrap_or(u16::MAX))
                / tour.held_secs.max(1e-3);
            println!("tour: {fps:.0} fps average while holding for shots");
            println!(
                "tour: {} mesh entities, {} different meshes",
                drawn.iter().count(),
                meshes.len()
            );
            exit.write(AppExit::Success);
        }
        return;
    };
    let now = world.0.seconds();
    if now < shot.at && tour.frames == 0 {
        clock.paused = false;
        clock.speed = if shot.at - now > 4 { 32 } else { 1 };
        return;
    }
    clock.paused = true;
    rig.zoom = shot.zoom;
    rig.zoom_target = shot.zoom;
    rig.platform = shot.platform;
    rig.yaw = shot.yaw;
    rig.look = 0.0;
    rig.view = shot.view;
    rig.snap = true;
    tour.frames += 1;
    if tour.frames > 10 {
        tour.held_frames += 1;
        tour.held_secs += time.delta_secs();
    }
    if tour.uncapped && tour.frames > 100 {
        tour.times.push(time.delta_secs());
    }
    if tour.frames == 40 {
        let path = format!("{}/{}.png", tour.dir, shot.name);
        println!("tour: {path} at railway second {now}");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
    if tour.frames >= tour.hold {
        if tour.uncapped {
            print_frame_times(shot.name, &mut tour.times);
        }
        tour.frames = 0;
        tour.next += 1;
    }
}

/// Median and slowest-percent frame time of one shot; empties the list.
fn print_frame_times(name: &str, times: &mut Vec<f32>) {
    times.sort_by(f32::total_cmp);
    let n = times.len();
    let ms = |i: usize| times.get(i).copied().unwrap_or(0.0) * 1000.0;
    println!(
        "tour: {name} frame time median {:.2} ms, 99th percentile {:.2} ms",
        ms(n / 2),
        ms(n * 99 / 100)
    );
    times.clear();
}
