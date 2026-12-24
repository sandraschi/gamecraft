//! Uhrwerk rendering and input (feature `render`).
//!
//! The tower is an octagonal stone shaft lit by moonlight through tall windows,
//! with great gilded gears turning in the dark below each floor. A floor is a ring
//! of stone landings over the shaft; brass bridges swing up and down, pendulums
//! sweep, turntables turn, wheels carry their platforms round. The apprentice is
//! a small brass automaton with a turning key in its back. Between floors the
//! camera climbs the shaft.
//!
//! Everything moving is drawn from the logic state: the state before the last tick
//! and the state after it, blended over the tick, so the picture is always what the
//! rules say.

use crate::hud::Hud;
use crate::uhrwerk::{clutch_toggle, wind_back, Climb, NextAction, Pace, Tower, UhrwerkAutoplay};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use gamecraft_sim::clockwork::{Action, Floor, Mode, Part, State, Style, Tile};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Height between floors of the tower.
pub const FLOOR_RISE: f32 = 9.0;

/// Meshes, materials, camera, light and keys for Uhrwerk.
#[derive(Debug, Clone, Copy, Default)]
pub struct UhrwerkRenderPlugin;

impl Plugin for UhrwerkRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UhrwerkKeysPlugin)
            .insert_resource(ClearColor(Color::srgb(0.02, 0.018, 0.03)))
            .insert_resource(GlobalAmbientLight {
                color: Color::srgb(1.0, 0.86, 0.7),
                brightness: 420.0,
                ..default()
            })
            .init_resource::<Built>()
            .init_resource::<Shaft>()
            .add_systems(Startup, (setup_assets, spawn_shaft, spawn_camera).chain())
            .add_systems(
                Update,
                (
                    build_floor,
                    animate,
                    apprentice,
                    camera_follow,
                    turn_gears,
                    title,
                    hud,
                )
                    .chain()
                    .after(keyboard),
            );
    }
}

/// The keyboard controls alone, without a picture (part of [`UhrwerkRenderPlugin`]; the
/// playtester uses it headless).
#[derive(Debug, Clone, Copy, Default)]
pub struct UhrwerkKeysPlugin;

impl Plugin for UhrwerkKeysPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, keyboard.in_set(crate::Controls));
    }
}

/// Radius of the shaft (sized to the widest floor, so the camera stays inside).
#[derive(Resource, Debug, Clone, Copy, Default)]
struct Shaft(f32);

/// Which floor the scene shows.
#[derive(Resource, Debug, Default)]
struct Built(Option<usize>);

/// Shared meshes and materials.
#[derive(Resource, Debug, Clone)]
struct Kit {
    cube: Handle<Mesh>,
    stone: Handle<StandardMaterial>,
    stone_dark: Handle<StandardMaterial>,
    brass: Handle<StandardMaterial>,
    gold: Handle<StandardMaterial>,
    iron: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    held: Handle<StandardMaterial>,
    back: Handle<StandardMaterial>,
    selected: Handle<StandardMaterial>,
    sphere: Handle<Mesh>,
    cylinder: Handle<Mesh>,
}

/// Part of the current floor (despawned on the climb).
#[derive(Component, Debug)]
struct FloorPart;

/// A gate cell: mechanism, cell index, its rest transform.
#[derive(Component, Debug, Clone, Copy)]
struct GateView {
    mech: usize,
    cell: usize,
    base: Vec3,
    style: Style,
}

/// A wheel's platform.
#[derive(Component, Debug, Clone, Copy)]
struct PlatformView {
    mech: usize,
}

/// A turntable's turning plank.
#[derive(Component, Debug, Clone, Copy)]
struct TurnView {
    mech: usize,
}

/// A pendulum (pivot above its cell).
#[derive(Component, Debug, Clone, Copy)]
struct PendulumView {
    mech: usize,
}

/// The apprentice and its key.
#[derive(Component, Debug)]
struct Apprentice;
#[derive(Component, Debug)]
struct WindKey;

/// A decorative gear: turns at `speed` radians per second about its own axis.
#[derive(Component, Debug)]
struct Gear {
    speed: f32,
}

/// The camera, and where it is heading.
#[derive(Component, Debug)]
struct TowerCam;

fn f(v: i32) -> f32 {
    f32::from(i16::try_from(v).unwrap_or(0))
}

fn base_y(floor: usize) -> f32 {
    f32::from(u16::try_from(floor).unwrap_or(0)) * FLOOR_RISE
}

/// Cell to world, centred on the shaft axis.
fn cell(fl: &Floor, floor: usize, x: i32, y: i32, lift: f32) -> Vec3 {
    Vec3::new(
        f(x) - f(fl.w - 1) / 2.0,
        base_y(floor) + lift,
        f(y) - f(fl.h - 1) / 2.0,
    )
}

fn mat(
    materials: &mut Assets<StandardMaterial>,
    color: Color,
    metal: f32,
    rough: f32,
    emissive: LinearRgba,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: color,
        metallic: metal,
        perceptual_roughness: rough,
        emissive,
        ..default()
    })
}

fn setup_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let kit = Kit {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(0.5)),
        cylinder: meshes.add(Cylinder::new(0.5, 1.0)),
        stone: mat(
            &mut materials,
            Color::srgb(0.46, 0.42, 0.38),
            0.0,
            0.85,
            LinearRgba::BLACK,
        ),
        stone_dark: mat(
            &mut materials,
            Color::srgb(0.18, 0.16, 0.17),
            0.0,
            0.95,
            LinearRgba::BLACK,
        ),
        brass: mat(
            &mut materials,
            Color::srgb(0.78, 0.58, 0.28),
            1.0,
            0.32,
            LinearRgba::BLACK,
        ),
        gold: mat(
            &mut materials,
            Color::srgb(0.95, 0.76, 0.32),
            1.0,
            0.22,
            LinearRgba::rgb(0.05, 0.035, 0.01),
        ),
        iron: mat(
            &mut materials,
            Color::srgb(0.12, 0.11, 0.12),
            0.9,
            0.5,
            LinearRgba::BLACK,
        ),
        glow: mat(
            &mut materials,
            Color::srgb(1.0, 0.82, 0.45),
            0.0,
            0.4,
            LinearRgba::rgb(6.0, 4.0, 1.6),
        ),
        held: mat(
            &mut materials,
            Color::srgb(0.5, 0.7, 1.0),
            1.0,
            0.25,
            LinearRgba::rgb(0.5, 0.9, 2.2),
        ),
        back: mat(
            &mut materials,
            Color::srgb(1.0, 0.45, 0.35),
            1.0,
            0.25,
            LinearRgba::rgb(2.2, 0.5, 0.3),
        ),
        selected: mat(
            &mut materials,
            Color::srgb(1.0, 0.86, 0.5),
            1.0,
            0.2,
            LinearRgba::rgb(1.2, 0.85, 0.3),
        ),
    };
    commands.insert_resource(kit);
}

/// A gear: hub, rim, teeth and spokes, lying flat (axis +Y) unless turned.
fn spawn_gear(
    commands: &mut Commands,
    kit: &Kit,
    pos: Vec3,
    radius: f32,
    teeth: u16,
    speed: f32,
    upright: bool,
) {
    let rot = if upright {
        Quat::from_rotation_x(FRAC_PI_2)
    } else {
        Quat::IDENTITY
    };
    commands
        .spawn((
            FloorPart,
            Gear { speed },
            Transform::from_translation(pos).with_rotation(rot),
            Visibility::default(),
        ))
        .with_children(|g| {
            let mut part = |m: &Handle<Mesh>, mt: &Handle<StandardMaterial>, t: Transform| {
                g.spawn((Mesh3d(m.clone()), MeshMaterial3d(mt.clone()), t));
            };
            part(
                &kit.cylinder,
                &kit.gold,
                Transform::from_scale(Vec3::new(radius * 2.0, 0.28, radius * 2.0)),
            );
            part(
                &kit.cylinder,
                &kit.iron,
                Transform::from_scale(Vec3::new(radius * 1.6, 0.3, radius * 1.6)),
            );
            part(
                &kit.cylinder,
                &kit.brass,
                Transform::from_scale(Vec3::new(radius * 0.45, 0.5, radius * 0.45)),
            );
            for k in 0..teeth {
                let a = f32::from(k) / f32::from(teeth) * TAU;
                part(
                    &kit.cube,
                    &kit.gold,
                    Transform::from_xyz(a.cos() * (radius + 0.12), 0.0, a.sin() * (radius + 0.12))
                        .with_rotation(Quat::from_rotation_y(-a))
                        .with_scale(Vec3::new(0.3, 0.26, 0.22)),
                );
            }
            for k in 0..6u16 {
                let a = f32::from(k) / 6.0 * TAU;
                part(
                    &kit.cube,
                    &kit.brass,
                    Transform::from_xyz(a.cos() * radius * 0.45, 0.0, a.sin() * radius * 0.45)
                        .with_rotation(Quat::from_rotation_y(-a))
                        .with_scale(Vec3::new(radius * 0.8, 0.18, 0.12)),
                );
            }
        });
}

/// The shaft: octagonal stone walls and moonlit windows, sized to the widest floor.
fn spawn_shaft(
    mut commands: Commands,
    tower: Res<Tower>,
    mut shaft: ResMut<Shaft>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let floors = tower.floors.len();
    let height = base_y(floors) + 20.0;
    let wall = materials.add(StandardMaterial {
        base_color: Color::srgb(0.2, 0.18, 0.2),
        perceptual_roughness: 0.95,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let moon = materials.add(StandardMaterial {
        base_color: Color::srgb(0.6, 0.7, 1.0),
        emissive: LinearRgba::rgb(0.9, 1.2, 2.4),
        ..default()
    });
    let wall_mesh = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let widest = tower
        .floors
        .iter()
        .map(|f| f.w.max(f.h))
        .max()
        .unwrap_or(12);
    let radius = f(widest) * 0.75 + 5.0;
    shaft.0 = radius;
    for side in 0..8u16 {
        let a = f32::from(side) / 8.0 * TAU;
        let (s, c) = a.sin_cos();
        commands.spawn((
            Mesh3d(wall_mesh.clone()),
            MeshMaterial3d(wall.clone()),
            Transform::from_xyz(c * radius, height / 2.0 - 12.0, s * radius)
                .with_rotation(Quat::from_rotation_y(-a + FRAC_PI_2))
                .with_scale(Vec3::new(radius * 0.84, height, 0.6)),
        ));
        // a tall lancet window on every other face of every floor
        if side % 2 == 1 {
            for fl in 0..floors {
                commands.spawn((
                    Mesh3d(wall_mesh.clone()),
                    MeshMaterial3d(moon.clone()),
                    Transform::from_xyz(c * (radius - 0.32), base_y(fl) + 3.0, s * (radius - 0.32))
                        .with_rotation(Quat::from_rotation_y(-a + FRAC_PI_2))
                        .with_scale(Vec3::new(1.1, 4.6, 0.06)),
                ));
            }
        }
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        TowerCam,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 0.62,
            near: 0.1,
            far: 400.0,
            ..default()
        }),
        Transform::from_xyz(0.0, 13.0, 15.0).looking_at(Vec3::ZERO, Vec3::Y),
        Bloom::NATURAL,
        DistanceFog {
            color: Color::srgb(0.03, 0.025, 0.045),
            directional_light_color: Color::srgba(0.6, 0.7, 1.0, 0.2),
            directional_light_exponent: 30.0,
            falloff: FogFalloff::Linear {
                start: 26.0,
                end: 80.0,
            },
        },
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 6_500.0,
            color: Color::srgb(0.7, 0.78, 1.0),
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-6.0, 20.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Build the floor the climb is on (and tear down the last one).
#[allow(clippy::too_many_lines, clippy::many_single_char_names)]
fn build_floor(
    mut commands: Commands,
    kit: Res<Kit>,
    tower: Res<Tower>,
    shaft: Res<Shaft>,
    climb: Res<Climb>,
    mut built: ResMut<Built>,
    old: Query<Entity, With<FloorPart>>,
) {
    if built.0 == Some(climb.floor) {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    built.0 = Some(climb.floor);
    let fi = climb.floor;
    let Some(fl) = tower.floors.get(fi) else {
        return;
    };
    // the great gears turning in the dark under this floor, and one on the far wall
    let gy = base_y(fi);
    let half = f(fl.w) / 2.0;
    let k = f32::from(u16::try_from(fi).unwrap_or(0));
    for (pos, r, teeth, speed, upright) in [
        (
            Vec3::new(-half * 0.45, gy - 3.4, 1.2),
            3.4,
            26u16,
            0.12 + k * 0.004,
            false,
        ),
        (Vec3::new(half * 0.5, gy - 4.8, -1.6), 2.3, 16, -0.19, false),
        (Vec3::new(0.0, gy - 7.0, 0.0), 4.4, 32, 0.07, false),
        (
            Vec3::new(0.0, gy + 2.6, -(shaft.0 - 0.9)),
            2.6,
            20,
            0.2,
            true,
        ),
    ] {
        spawn_gear(&mut commands, &kit, pos, r, teeth, speed, upright);
    }
    let piece = |commands: &mut Commands, m: &Handle<StandardMaterial>, t: Transform| {
        commands.spawn((
            FloorPart,
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(m.clone()),
            t,
        ));
    };
    // landings
    let mut lamps = 0;
    for y in 0..fl.h {
        for x in 0..fl.w {
            let t = fl.tile(x, y);
            if t == Tile::Void {
                continue;
            }
            let p = cell(fl, fi, x, y, -0.2);
            let m = if (x + y) % 2 == 0 {
                &kit.stone
            } else {
                &kit.stone_dark
            };
            piece(
                &mut commands,
                m,
                Transform::from_translation(p).with_scale(Vec3::new(0.98, 0.4, 0.98)),
            );
            // a stone corbel under the landing, so it reads as built out over the shaft
            piece(
                &mut commands,
                &kit.stone_dark,
                Transform::from_translation(p - Vec3::Y * 0.6).with_scale(Vec3::new(0.7, 0.8, 0.7)),
            );
            if t == Tile::Exit {
                // a spiral stair going up into the dark, and its light
                for k in 0..8u16 {
                    let a = f32::from(k) * 0.7;
                    let q = cell(fl, fi, x, y, 0.1 + f32::from(k) * 0.32)
                        + Vec3::new(a.cos() * 0.25, 0.0, a.sin() * 0.25);
                    piece(
                        &mut commands,
                        &kit.gold,
                        Transform::from_translation(q)
                            .with_rotation(Quat::from_rotation_y(-a))
                            .with_scale(Vec3::new(0.7, 0.08, 0.26)),
                    );
                }
                commands.spawn((
                    FloorPart,
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.glow.clone()),
                    Transform::from_translation(cell(fl, fi, x, y, 2.8))
                        .with_scale(Vec3::splat(0.35)),
                ));
                commands.spawn((
                    FloorPart,
                    PointLight {
                        color: Color::srgb(1.0, 0.8, 0.45),
                        intensity: 120_000.0,
                        range: 9.0,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(cell(fl, fi, x, y, 2.2)),
                ));
            }
            if t == Tile::Start || (t == Tile::Stone && lamps < 4 && (x + 2 * y) % 7 == 0) {
                lamps += 1;
                piece(
                    &mut commands,
                    &kit.iron,
                    Transform::from_translation(cell(fl, fi, x, y, 0.55))
                        .with_scale(Vec3::new(0.06, 1.1, 0.06)),
                );
                commands.spawn((
                    FloorPart,
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.glow.clone()),
                    Transform::from_translation(cell(fl, fi, x, y, 1.15))
                        .with_scale(Vec3::splat(0.16)),
                ));
                commands.spawn((
                    FloorPart,
                    PointLight {
                        color: Color::srgb(1.0, 0.72, 0.4),
                        intensity: 60_000.0,
                        range: 7.0,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(cell(fl, fi, x, y, 1.2)),
                ));
            }
        }
    }
    // mechanisms
    for (mi, mech) in fl.mechs.iter().enumerate() {
        match (&mech.part, mech.style) {
            (Part::Gate { cells, .. }, Style::Turntable) => {
                let c = cells.first().copied().unwrap_or((0, 0));
                let p = cell(fl, fi, c.0, c.1, -0.05);
                commands.spawn((
                    FloorPart,
                    Mesh3d(kit.cylinder.clone()),
                    MeshMaterial3d(kit.iron.clone()),
                    Transform::from_translation(p - Vec3::Y * 0.12)
                        .with_scale(Vec3::new(1.4, 0.12, 1.4)),
                ));
                commands.spawn((
                    FloorPart,
                    TurnView { mech: mi },
                    Mesh3d(kit.cube.clone()),
                    MeshMaterial3d(kit.brass.clone()),
                    Transform::from_translation(p).with_scale(Vec3::new(2.96, 0.14, 0.9)),
                ));
            }
            (Part::Gate { cells, .. }, Style::Pendulum) => {
                for &(x, y) in cells {
                    let pivot = cell(fl, fi, x, y, 4.6);
                    piece(
                        &mut commands,
                        &kit.iron,
                        Transform::from_translation(pivot + Vec3::Y * 0.1)
                            .with_scale(Vec3::new(0.25, 0.25, 2.6)),
                    );
                    commands
                        .spawn((
                            FloorPart,
                            PendulumView { mech: mi },
                            Transform::from_translation(pivot),
                            Visibility::default(),
                        ))
                        .with_children(|p| {
                            p.spawn((
                                Mesh3d(kit.cube.clone()),
                                MeshMaterial3d(kit.brass.clone()),
                                Transform::from_xyz(0.0, -2.0, 0.0)
                                    .with_scale(Vec3::new(0.06, 4.0, 0.06)),
                            ));
                            p.spawn((
                                Mesh3d(kit.cylinder.clone()),
                                MeshMaterial3d(kit.gold.clone()),
                                Transform::from_xyz(0.0, -4.1, 0.0)
                                    .with_rotation(Quat::from_rotation_z(FRAC_PI_2))
                                    .with_scale(Vec3::new(0.9, 0.22, 0.9)),
                            ));
                        });
                }
            }
            (Part::Gate { cells, .. }, style) => {
                for (ci, &(x, y)) in cells.iter().enumerate() {
                    let base = cell(fl, fi, x, y, -0.07);
                    commands.spawn((
                        FloorPart,
                        GateView {
                            mech: mi,
                            cell: ci,
                            base,
                            style,
                        },
                        Mesh3d(kit.cube.clone()),
                        MeshMaterial3d(kit.brass.clone()),
                        Transform::from_translation(base).with_scale(Vec3::new(0.94, 0.14, 0.9)),
                    ));
                }
            }
            (Part::Wheel { path }, _) => {
                let mut cx = 0.0;
                let mut cz = 0.0;
                for &(x, y) in path {
                    let p = cell(fl, fi, x, y, -0.3);
                    cx += p.x;
                    cz += p.z;
                    piece(
                        &mut commands,
                        &kit.iron,
                        Transform::from_translation(p).with_scale(Vec3::new(0.5, 0.1, 0.5)),
                    );
                }
                let n = f32::from(u16::try_from(path.len().max(1)).unwrap_or(1));
                let centre = Vec3::new(cx / n, base_y(fi) - 0.6, cz / n);
                commands.spawn((
                    FloorPart,
                    Gear { speed: 0.6 },
                    Mesh3d(kit.cylinder.clone()),
                    MeshMaterial3d(kit.gold.clone()),
                    Transform::from_translation(centre).with_scale(Vec3::new(1.4, 0.2, 1.4)),
                ));
                commands.spawn((
                    FloorPart,
                    PlatformView { mech: mi },
                    Mesh3d(kit.cube.clone()),
                    MeshMaterial3d(kit.brass.clone()),
                    Transform::from_translation(cell(fl, fi, 0, 0, -0.05))
                        .with_scale(Vec3::new(0.92, 0.16, 0.92)),
                ));
            }
        }
    }
    // the apprentice: a brass automaton with a key in its back
    let start = fl.start();
    commands
        .spawn((
            FloorPart,
            Apprentice,
            Transform::from_translation(cell(fl, fi, start.0, start.1, 0.0)),
            Visibility::default(),
        ))
        .with_children(|a| {
            a.spawn((
                Mesh3d(kit.cylinder.clone()),
                MeshMaterial3d(kit.brass.clone()),
                Transform::from_xyz(0.0, 0.38, 0.0).with_scale(Vec3::new(0.36, 0.5, 0.36)),
            ));
            a.spawn((
                Mesh3d(kit.sphere.clone()),
                MeshMaterial3d(kit.gold.clone()),
                Transform::from_xyz(0.0, 0.8, 0.0).with_scale(Vec3::splat(0.32)),
            ));
            a.spawn((
                Mesh3d(kit.sphere.clone()),
                MeshMaterial3d(kit.glow.clone()),
                Transform::from_xyz(0.08, 0.84, 0.14).with_scale(Vec3::splat(0.06)),
            ));
            a.spawn((
                Mesh3d(kit.sphere.clone()),
                MeshMaterial3d(kit.glow.clone()),
                Transform::from_xyz(-0.08, 0.84, 0.14).with_scale(Vec3::splat(0.06)),
            ));
            a.spawn((
                WindKey,
                Transform::from_xyz(0.0, 0.45, -0.25),
                Visibility::default(),
            ))
            .with_children(|k| {
                k.spawn((
                    Mesh3d(kit.cube.clone()),
                    MeshMaterial3d(kit.gold.clone()),
                    Transform::from_xyz(0.0, 0.0, -0.05).with_scale(Vec3::new(0.05, 0.05, 0.14)),
                ));
                k.spawn((
                    Mesh3d(kit.cube.clone()),
                    MeshMaterial3d(kit.gold.clone()),
                    Transform::from_xyz(0.0, 0.0, -0.13).with_scale(Vec3::new(0.3, 0.12, 0.04)),
                ));
            });
        });
}

/// How far into the current tick (0 just after it, 1 at the next).
fn blend(climb: &Climb, pace: Pace) -> f32 {
    (climb.tick_t / pace.0).clamp(0.0, 1.0)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn gate_open(fl: &Floor, mech: usize, cell: usize, s: &State) -> f32 {
    match fl.mechs.get(mech).map(|m| &m.part) {
        Some(Part::Gate { open, .. }) => {
            let mask = open.get(cell).copied().unwrap_or(0);
            if mask & (1u16 << s.phase[mech]) == 0 {
                0.0
            } else {
                1.0
            }
        }
        _ => 0.0,
    }
}

/// Material showing a mechanism's clutch: held blue, backwards red, selected gold.
fn clutch_mat(
    kit: &Kit,
    climb: &Climb,
    mech: usize,
    normal: &Handle<StandardMaterial>,
) -> Handle<StandardMaterial> {
    match climb.state.mode.get(mech) {
        Some(Mode::Hold) => kit.held.clone(),
        Some(Mode::Back) => kit.back.clone(),
        _ if mech == climb.selected => kit.selected.clone(),
        _ => normal.clone(),
    }
}

/// Move every mechanism to where the rules have it, blended over the tick.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn animate(
    pace: Res<Pace>,
    kit: Res<Kit>,
    tower: Res<Tower>,
    climb: Res<Climb>,
    mut gates: Query<
        (
            &GateView,
            &mut Transform,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        (
            Without<PlatformView>,
            Without<TurnView>,
            Without<PendulumView>,
        ),
    >,
    mut platforms: Query<
        (
            &PlatformView,
            &mut Transform,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        (Without<GateView>, Without<TurnView>, Without<PendulumView>),
    >,
    mut turns: Query<
        (
            &TurnView,
            &mut Transform,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        (
            Without<GateView>,
            Without<PlatformView>,
            Without<PendulumView>,
        ),
    >,
    mut pendulums: Query<
        (&PendulumView, &mut Transform),
        (Without<GateView>, Without<PlatformView>, Without<TurnView>),
    >,
) {
    let Some(fl) = tower.floors.get(climb.floor) else {
        return;
    };
    let t = smooth(blend(&climb, *pace));
    for (g, mut tr, mut m) in &mut gates {
        let open = gate_open(fl, g.mech, g.cell, &climb.prev) * (1.0 - t)
            + gate_open(fl, g.mech, g.cell, &climb.state) * t;
        // a bridge swings down into the shaft when it is not across
        tr.translation = g.base - Vec3::Y * (1.0 - open) * 1.3;
        tr.rotation = Quat::from_rotation_z((1.0 - open) * 1.15);
        let _ = g.style;
        m.0 = clutch_mat(&kit, &climb, g.mech, &kit.brass);
    }
    for (p, mut tr, mut m) in &mut platforms {
        let a = fl.platform(p.mech, &climb.prev).unwrap_or((0, 0));
        let b = fl.platform(p.mech, &climb.state).unwrap_or(a);
        tr.translation =
            cell(fl, climb.floor, a.0, a.1, -0.05).lerp(cell(fl, climb.floor, b.0, b.1, -0.05), t);
        m.0 = clutch_mat(&kit, &climb, p.mech, &kit.brass);
    }
    for (tv, mut tr, mut m) in &mut turns {
        // east-west arm open: plank along x; otherwise along z
        let ew = |s: &State| match fl.mechs.get(tv.mech).map(|mm| &mm.part) {
            Some(Part::Gate { open, .. }) => open
                .get(1)
                .is_some_and(|mask| mask & (1u16 << s.phase[tv.mech]) != 0),
            _ => true,
        };
        let a0 = if ew(&climb.prev) { 0.0 } else { FRAC_PI_2 };
        let a1 = if ew(&climb.state) { 0.0 } else { FRAC_PI_2 };
        tr.rotation = Quat::from_rotation_y(a0 + (a1 - a0) * t);
        m.0 = clutch_mat(&kit, &climb, tv.mech, &kit.brass);
    }
    for (pv, mut tr) in &mut pendulums {
        // the bob hangs over its cell while the cell is closed, and swings out when open
        let swing = |s: &State| {
            let open = gate_open(fl, pv.mech, 0, s);
            let side = if s.phase[pv.mech].is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            open * side * 0.95
        };
        let a = swing(&climb.prev) * (1.0 - t) + swing(&climb.state) * t;
        tr.rotation = Quat::from_rotation_z(a);
    }
}

/// The apprentice walks (or rides) from its last cell to its new one; its key turns.
fn apprentice(
    time: Res<Time>,
    pace: Res<Pace>,
    tower: Res<Tower>,
    climb: Res<Climb>,
    mut who: Query<&mut Transform, (With<Apprentice>, Without<WindKey>)>,
    mut keys: Query<&mut Transform, (With<WindKey>, Without<Apprentice>)>,
) {
    let Some(fl) = tower.floors.get(climb.floor) else {
        return;
    };
    let t = smooth(blend(&climb, *pace));
    let a = cell(fl, climb.floor, climb.prev.x, climb.prev.y, 0.0);
    let b = cell(fl, climb.floor, climb.state.x, climb.state.y, 0.0);
    for mut tr in &mut who {
        let hop = (t * std::f32::consts::PI).sin() * if a.distance(b) > 0.1 { 0.18 } else { 0.0 };
        tr.translation = a.lerp(b, t) + Vec3::Y * hop;
        let d = b - a;
        if d.length_squared() > 0.01 {
            tr.rotation = Quat::from_rotation_y(d.x.atan2(d.z));
        }
        if climb.done_for.is_some() {
            tr.rotation *= Quat::from_rotation_y(time.delta_secs() * 4.0);
        }
    }
    for mut k in &mut keys {
        k.rotation *= Quat::from_rotation_z(time.delta_secs() * 2.5);
    }
}

/// The camera climbs with the floors and frames the one being played.
fn camera_follow(
    time: Res<Time>,
    tower: Res<Tower>,
    shaft: Res<Shaft>,
    climb: Res<Climb>,
    mut cam: Query<&mut Transform, With<TowerCam>>,
) {
    let Some(fl) = tower.floors.get(climb.floor) else {
        return;
    };
    let span = f(fl.w.max(fl.h));
    let target = Vec3::new(0.0, base_y(climb.floor), 0.4);
    // high and close in, always inside the shaft wall
    let reach = (shaft.0 - 1.6).max(2.0);
    let eye = target
        + Vec3::new(
            span * 0.05,
            span * 0.78 + 3.5,
            (span * 0.5 + 2.0).min(reach),
        );
    let k = 1.0 - (-2.2 * time.delta_secs()).exp();
    for mut tr in &mut cam {
        let pos = tr.translation.lerp(eye, k);
        tr.translation = pos;
        tr.look_at(target, Vec3::Y);
    }
}

fn turn_gears(time: Res<Time>, climb: Res<Climb>, mut gears: Query<(&Gear, &mut Transform)>) {
    // the tower's gears stand still while the clock is stopped
    let run = if climb.paused { 0.0 } else { 1.0 };
    for (g, mut tr) in &mut gears {
        tr.rotate_local_y(g.speed * run * time.delta_secs());
    }
}

/// Arrow keys or WASD: step on the next tick. Tab: next mechanism. H: hold or release
/// it. R: run it backwards (where the floor allows). Space: stop or start the clock.
/// Backspace: wind back one tick. Enter: one tick while stopped.
fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    tower: Res<Tower>,
    mut climb: ResMut<Climb>,
    mut next: ResMut<NextAction>,
    auto: Option<Res<UhrwerkAutoplay>>,
) {
    if auto.is_some() {
        return;
    }
    let Some(fl) = tower.floors.get(climb.floor) else {
        return;
    };
    let pressed = |a: KeyCode, b: KeyCode| keys.just_pressed(a) || keys.just_pressed(b);
    if pressed(KeyCode::ArrowUp, KeyCode::KeyW) {
        next.0 = Some(Action::Step(0, -1));
    } else if pressed(KeyCode::ArrowDown, KeyCode::KeyS) {
        next.0 = Some(Action::Step(0, 1));
    } else if pressed(KeyCode::ArrowLeft, KeyCode::KeyA) {
        next.0 = Some(Action::Step(-1, 0));
    } else if pressed(KeyCode::ArrowRight, KeyCode::KeyD) {
        next.0 = Some(Action::Step(1, 0));
    }
    if keys.just_pressed(KeyCode::Tab) && !fl.mechs.is_empty() {
        climb.selected = (climb.selected + 1) % fl.mechs.len();
    }
    if keys.just_pressed(KeyCode::KeyH) && fl.clutches > 0 {
        next.0 = Some(clutch_toggle(&climb, false));
    }
    if keys.just_pressed(KeyCode::KeyR) && fl.reverse {
        next.0 = Some(clutch_toggle(&climb, true));
    }
    if keys.just_pressed(KeyCode::Space) {
        climb.paused = !climb.paused;
    }
    if keys.just_pressed(KeyCode::Enter) && climb.paused && next.0.is_none() {
        next.0 = Some(Action::Wait);
    }
    if keys.just_pressed(KeyCode::Backspace) {
        wind_back(&mut climb);
        climb.paused = true;
    }
}

/// Floor, ticks and clutch in the window title (this crate builds no UI text).
fn title(
    tower: Res<Tower>,
    climb: Res<Climb>,
    auto: Option<Res<UhrwerkAutoplay>>,
    mut windows: Query<&mut Window>,
) {
    if !climb.is_changed() {
        return;
    }
    let Some(fl) = tower.floors.get(climb.floor) else {
        return;
    };
    let wing = tower.wings.get(climb.floor).copied().unwrap_or("");
    let par = tower
        .answers
        .get(climb.floor)
        .cloned()
        .flatten()
        .map(|a| a.len());
    let clutch = if fl.clutches == 0 {
        String::new()
    } else {
        let engaged = climb.state.mode[..fl.mechs.len()]
            .iter()
            .filter(|m| **m != Mode::Run)
            .count();
        format!(
            "  |  clutch {engaged}/{} on gear {} of {} (Tab, H{})",
            fl.clutches,
            climb.selected + 1,
            fl.mechs.len(),
            if fl.reverse { ", R" } else { "" }
        )
    };
    let state = if climb.won {
        "  |  the tower is wound".to_string()
    } else if climb.done_for.is_some() {
        "  |  up the stair".to_string()
    } else if climb.paused {
        "  |  clock stopped (Space)".to_string()
    } else {
        String::new()
    };
    let who = if auto.is_some() { "  |  autoplay" } else { "" };
    let text = format!(
        "Uhrwerk  |  {wing}: {} ({}/{})  |  tick {}{}{clutch}{state}{who}",
        fl.name,
        climb.floor + 1,
        tower.floors.len(),
        climb.ticks,
        par.map_or(String::new(), |p| format!(", par {p}")),
    );
    for mut w in &mut windows {
        if w.title != text {
            w.title.clone_from(&text);
        }
    }
}

/// The on-screen panel: where you are, what the clock is doing, the controls.
#[allow(clippy::needless_pass_by_value, clippy::format_push_string)]
fn hud(
    tower: Res<Tower>,
    climb: Res<Climb>,
    auto: Option<Res<UhrwerkAutoplay>>,
    hud: Option<ResMut<Hud>>,
) {
    let Some(mut hud) = hud else { return };
    if !climb.is_changed() && !hud.is_added() {
        return;
    }
    let Some(fl) = tower.floors.get(climb.floor) else {
        return;
    };
    let wing = tower.wings.get(climb.floor).copied().unwrap_or("");
    let par = tower
        .answers
        .get(climb.floor)
        .cloned()
        .flatten()
        .map_or(0, |a| a.len());
    let mut status = format!("Tick {}   (par {par})", climb.ticks);
    status.push_str(if climb.paused {
        "\nClock stopped: each step runs one tick"
    } else {
        "\nClock running: the tower ticks on its own"
    });
    if fl.clutches > 0 {
        let engaged = climb.state.mode[..fl.mechs.len()]
            .iter()
            .filter(|m| **m != Mode::Run)
            .count();
        status.push_str(&format!(
            "\nClutch: {engaged} of {} in use, gear {} of {} selected{}",
            fl.clutches,
            climb.selected + 1,
            fl.mechs.len(),
            if fl.reverse {
                ", may run backwards"
            } else {
                ""
            }
        ));
    }
    if climb.unwound > 0 {
        status.push_str(&format!(
            "\nThe clock saved you {} time(s) from the shaft",
            climb.unwound
        ));
    }
    let mut help = String::from("Arrows/WASD or stick: step   Space/Start: run or stop the clock   Enter/A: one tick   Backspace/B: wind back");
    if fl.clutches > 0 {
        help.push_str("   Tab/LB/RB: pick gear   H/X: hold it");
        if fl.reverse {
            help.push_str("   R/Y: run it backwards");
        }
    }
    let card = if climb.won {
        Some("The tower is wound.\nAll twenty floors climbed.".to_string())
    } else if climb.done_for.is_some() {
        Some(format!(
            "{} climbed in {} ticks (par {par})\nUp the stair...",
            fl.name, climb.ticks
        ))
    } else if climb.ticks == 0 && climb.paused && auto.is_none() {
        Some(format!(
            "Floor {}: {}\nReach the golden stair. Bridges, pendulums and wheels move on every tick;\nstep when the way is there. Space starts the clock, or step tick by tick.",
            climb.floor + 1,
            fl.name
        ))
    } else {
        None
    };
    let new = Hud {
        title: format!(
            "Uhrwerk   {wing}: {} ({}/{})",
            fl.name,
            climb.floor + 1,
            tower.floors.len()
        ),
        status,
        help: if auto.is_some() {
            "Autoplay: the solver climbs at par".to_string()
        } else {
            help
        },
        card,
    };
    if *hud != new {
        *hud = new;
    }
}
