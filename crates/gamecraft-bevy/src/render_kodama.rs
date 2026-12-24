//! Kodama rendering and input (feature `render`).
//!
//! Each valley is rebuilt when the campaign moves on: ground, water or paddies, trees
//! of the season, torii shrines and one entity per creature, whose transforms are
//! copied from the sim arrays every frame. All creatures of a look share one mesh and
//! one material, so they draw as a few instanced batches. Sim (x, y) maps to world
//! (x, z) centred on the origin.
//!
//! The season sets the light: spring daylight, a summer night where only fireflies
//! and lanterns glow, an orange autumn dusk, white winter overcast with snow falling
//! downwind. Petals, leaves and snow are decoration only and never touch the sim.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]

use crate::hud::Hud;
use crate::kodama::{KodamaAutoplay, Spirit, Valley, VALLEY_PAUSE};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use gamecraft_sim::kodama::{
    Charm, CharmKind, Order, Season, ARENA, FEAR_RANGE, WAKE_STEPS, WIND_HALF_WIDTH, WIND_LENGTH,
};
use std::f32::consts::{FRAC_PI_2, TAU};

const HALF: f32 = ARENA / 2.0;
const SPIRIT_SPEED: f32 = 45.0;
const DRIFTERS: usize = 700;

/// Meshes, materials, camera, light, keys and a readout in the window title.
#[derive(Debug, Clone, Copy, Default)]
pub struct KodamaRenderPlugin;

impl Plugin for KodamaRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(KodamaKeysPlugin)
            .insert_resource(ClearColor(Color::srgb(0.5, 0.6, 0.7)))
            .insert_resource(GlobalAmbientLight {
                color: Color::WHITE,
                brightness: 400.0,
                ..default()
            })
            .init_resource::<Built>()
            .add_systems(Startup, (setup_kit, spawn_camera).chain())
            .add_systems(
                Update,
                (
                    build_valley,
                    sync_creatures,
                    sync_fireflies,
                    sync_hawks,
                    sync_charms,
                    sync_shrines,
                    sync_spirit,
                    drift,
                    camera_rig,
                    title,
                    hud,
                    click,
                )
                    .chain()
                    .after(keyboard),
            );
    }
}

/// The keyboard controls alone, without a picture (part of [`KodamaRenderPlugin`]; the
/// playtester uses it headless).
#[derive(Debug, Clone, Copy, Default)]
pub struct KodamaKeysPlugin;

impl Plugin for KodamaKeysPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(CamMode { overview: false })
            .add_systems(Update, keyboard.in_set(crate::Controls));
    }
}

/// Which valley (and attempt) the scene shows.
#[derive(Resource, Debug, Default)]
struct Built(Option<(usize, u32)>);

/// Camera: following the creatures, or the whole valley.
#[derive(Resource, Debug, Clone, Copy)]
pub(crate) struct CamMode {
    pub(crate) overview: bool,
}

#[derive(Component, Debug)]
struct MainCam;
#[derive(Component, Debug)]
struct Sun;
/// Part of the current valley (despawned when it changes).
#[derive(Component, Debug)]
struct ValleyPart;
/// A creature: sim index and its height above ground.
#[derive(Component, Debug)]
struct Creature {
    index: usize,
    height: f32,
}
/// A firefly's last drawn state (lit or dark).
#[derive(Component, Debug)]
struct Glow(bool);
#[derive(Component, Debug)]
struct HawkView(usize);
/// The drawing of the charm in slot `0`.
#[derive(Component, Debug)]
struct CharmView(usize, CharmKind);
/// A shrine's glowing parts, by shrine index.
#[derive(Component, Debug)]
struct ShrineGlow(usize);
#[derive(Component, Debug)]
struct SpiritView;
/// Falling petal, leaf or snowflake: its own seed.
#[derive(Component, Debug)]
struct Drifter(u32);

/// Meshes and materials used everywhere.
#[derive(Resource, Debug, Clone)]
struct Kit {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    cylinder: Handle<Mesh>,
    cone: Handle<Mesh>,
    disc: Handle<Mesh>,
    ring: Handle<Mesh>,
    flat: Handle<Mesh>,
    lamp: Handle<StandardMaterial>,
    paper: Handle<StandardMaterial>,
    vermilion: Handle<StandardMaterial>,
    black: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
    wind: Handle<StandardMaterial>,
    oni: Handle<StandardMaterial>,
    fear_ring: Handle<StandardMaterial>,
    firefly_on: Handle<StandardMaterial>,
    firefly_off: Handle<StandardMaterial>,
    hawk: Handle<StandardMaterial>,
    spirit: Handle<StandardMaterial>,
}

fn to_world(x: f32, y: f32, h: f32) -> Vec3 {
    Vec3::new(x - HALF, h, y - HALF)
}

fn lit(
    materials: &mut Assets<StandardMaterial>,
    base: Color,
    glow: LinearRgba,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: base,
        emissive: glow,
        perceptual_roughness: 0.6,
        ..default()
    })
}

fn plain(
    materials: &mut Assets<StandardMaterial>,
    base: Color,
    rough: f32,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: base,
        perceptual_roughness: rough,
        ..default()
    })
}

fn setup_kit(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let kit = Kit {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(0.5)),
        cylinder: meshes.add(Cylinder::new(0.5, 1.0)),
        cone: meshes.add(Cone {
            radius: 0.5,
            height: 1.0,
        }),
        disc: meshes.add(Circle::new(1.0)),
        ring: meshes.add(Annulus::new(0.93, 1.0)),
        flat: meshes.add(Rectangle::new(1.0, 1.0)),
        lamp: lit(
            &mut materials,
            Color::srgb(1.0, 0.8, 0.5),
            LinearRgba::rgb(9.0, 5.0, 1.8),
        ),
        paper: lit(
            &mut materials,
            Color::srgb(1.0, 0.92, 0.8),
            LinearRgba::rgb(2.0, 1.3, 0.6),
        ),
        vermilion: plain(&mut materials, Color::srgb(0.85, 0.2, 0.1), 0.6),
        black: plain(&mut materials, Color::srgb(0.06, 0.05, 0.05), 0.7),
        stone: plain(&mut materials, Color::srgb(0.55, 0.55, 0.52), 0.9),
        white: plain(&mut materials, Color::srgb(0.96, 0.96, 0.95), 0.7),
        wind: materials.add(StandardMaterial {
            base_color: Color::srgba(0.7, 0.95, 1.0, 0.16),
            emissive: LinearRgba::rgb(0.2, 0.35, 0.4),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        }),
        oni: lit(
            &mut materials,
            Color::srgb(0.75, 0.05, 0.05),
            LinearRgba::rgb(0.6, 0.02, 0.02),
        ),
        fear_ring: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.2, 0.15, 0.5),
            emissive: LinearRgba::rgb(1.2, 0.15, 0.1),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        }),
        firefly_on: materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 1.0, 0.4),
            emissive: LinearRgba::rgb(9.0, 12.0, 2.5),
            unlit: true,
            ..default()
        }),
        firefly_off: materials.add(StandardMaterial {
            base_color: Color::srgb(0.2, 0.25, 0.08),
            emissive: LinearRgba::rgb(0.35, 0.5, 0.08),
            unlit: true,
            ..default()
        }),
        hawk: plain(&mut materials, Color::srgb(0.22, 0.12, 0.08), 0.8),
        spirit: lit(
            &mut materials,
            Color::srgb(0.95, 1.0, 0.95),
            LinearRgba::rgb(1.6, 2.0, 1.7),
        ),
    };
    commands.insert_resource(kit);
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        MainCam,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 0.75,
            near: 0.3,
            far: 1500.0,
            ..default()
        }),
        Transform::from_xyz(0.0, 130.0, 110.0).looking_at(Vec3::ZERO, Vec3::Y),
        Bloom::NATURAL,
        DistanceFog {
            color: Color::srgb(0.6, 0.7, 0.8),
            directional_light_color: Color::NONE,
            directional_light_exponent: 30.0,
            falloff: FogFalloff::Linear {
                start: 220.0,
                end: 600.0,
            },
        },
    ));
    commands.spawn((
        Sun,
        DirectionalLight {
            illuminance: 8_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-120.0, 200.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Sky, ground, light and fog of a season.
struct Look {
    sky: Color,
    ground: Color,
    sun: Color,
    lux: f32,
    sun_from: Vec3,
    ambient: f32,
    fog: Color,
    fog_start: f32,
}

fn look(season: Season) -> Look {
    match season {
        Season::Spring => Look {
            sky: Color::srgb(0.72, 0.82, 0.92),
            ground: Color::srgb(0.36, 0.5, 0.25),
            sun: Color::srgb(1.0, 0.96, 0.88),
            lux: 9_000.0,
            sun_from: Vec3::new(-120.0, 220.0, 60.0),
            ambient: 650.0,
            fog: Color::srgb(0.8, 0.85, 0.9),
            fog_start: 230.0,
        },
        Season::Summer => Look {
            sky: Color::srgb(0.01, 0.015, 0.04),
            ground: Color::srgb(0.04, 0.07, 0.05),
            sun: Color::srgb(0.6, 0.7, 1.0),
            lux: 900.0,
            sun_from: Vec3::new(80.0, 200.0, -100.0),
            ambient: 90.0,
            fog: Color::srgb(0.01, 0.02, 0.04),
            fog_start: 160.0,
        },
        Season::Autumn => Look {
            sky: Color::srgb(0.85, 0.5, 0.3),
            ground: Color::srgb(0.38, 0.27, 0.15),
            sun: Color::srgb(1.0, 0.65, 0.35),
            lux: 6_000.0,
            sun_from: Vec3::new(-220.0, 70.0, -60.0),
            ambient: 380.0,
            fog: Color::srgb(0.7, 0.45, 0.32),
            fog_start: 200.0,
        },
        Season::Winter => Look {
            sky: Color::srgb(0.78, 0.82, 0.88),
            ground: Color::srgb(0.88, 0.9, 0.94),
            sun: Color::srgb(0.85, 0.9, 1.0),
            lux: 4_500.0,
            sun_from: Vec3::new(60.0, 200.0, 120.0),
            ambient: 800.0,
            fog: Color::srgb(0.85, 0.88, 0.92),
            fog_start: 120.0,
        },
    }
}

/// Rebuild the scene when the valley (or the attempt) changes.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn build_valley(
    mut commands: Commands,
    kit: Res<Kit>,
    valley: Res<Valley>,
    mut built: ResMut<Built>,
    old: Query<Entity, With<ValleyPart>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut fog: Query<&mut DistanceFog, With<MainCam>>,
) {
    let key = (valley.index, valley.attempt);
    if built.0 == Some(key) {
        return;
    }
    built.0 = Some(key);
    for e in &old {
        commands.entity(e).despawn();
    }
    let g = &valley.garden;
    let level = &g.level;
    let season = level.season;
    let lk = look(season);
    clear.0 = lk.sky;
    ambient.brightness = lk.ambient;
    for (mut light, mut t) in &mut sun {
        light.illuminance = lk.lux;
        light.color = lk.sun;
        *t = Transform::from_translation(lk.sun_from).looking_at(Vec3::ZERO, Vec3::Y);
    }
    for mut f in &mut fog {
        f.color = lk.fog;
        f.falloff = FogFalloff::Linear {
            start: lk.fog_start,
            end: lk.fog_start + 380.0,
        };
    }
    let part = |commands: &mut Commands,
                mesh: &Handle<Mesh>,
                mat: &Handle<StandardMaterial>,
                t: Transform| {
        commands.spawn((
            ValleyPart,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            t,
        ));
    };
    let flat = Quat::from_rotation_x(-FRAC_PI_2);
    // ground, and a ring of hills round the valley
    let ground = plain(&mut materials, lk.ground, 0.95);
    part(
        &mut commands,
        &kit.cube,
        &ground,
        Transform::from_xyz(0.0, -0.5, 0.0).with_scale(Vec3::new(
            ARENA + 400.0,
            1.0,
            ARENA + 400.0,
        )),
    );
    let hill = plain(
        &mut materials,
        match season {
            Season::Spring => Color::srgb(0.25, 0.38, 0.2),
            Season::Summer => Color::srgb(0.02, 0.035, 0.03),
            Season::Autumn => Color::srgb(0.45, 0.2, 0.1),
            Season::Winter => Color::srgb(0.8, 0.83, 0.88),
        },
        0.95,
    );
    for k in 0..28u16 {
        let a = f32::from(k) / 28.0 * TAU;
        let r = 215.0 + f32::from(k % 3) * 18.0;
        let h = 40.0 + f32::from((k * 7) % 5) * 14.0;
        part(
            &mut commands,
            &kit.sphere,
            &hill,
            Transform::from_xyz(a.cos() * r, -h * 0.25, a.sin() * r).with_scale(Vec3::new(
                90.0,
                h * 1.6,
                90.0,
            )),
        );
    }
    // water: the river in spring, rice paddies on a summer night
    match season {
        Season::Spring => {
            let water = materials.add(StandardMaterial {
                base_color: Color::srgb(0.18, 0.38, 0.45),
                perceptual_roughness: 0.08,
                metallic: 0.2,
                reflectance: 0.8,
                ..default()
            });
            for route in &level.routes {
                for w in route.windows(2) {
                    let (a, b) = (w[0], w[1]);
                    let mid = to_world(f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1), 0.04);
                    let len = (b.0 - a.0).hypot(b.1 - a.1);
                    let ang = (b.1 - a.1).atan2(b.0 - a.0);
                    part(
                        &mut commands,
                        &kit.flat,
                        &water,
                        Transform::from_translation(mid)
                            .with_rotation(Quat::from_rotation_y(-ang) * flat)
                            .with_scale(Vec3::new(len, 18.0, 1.0)),
                    );
                    part(
                        &mut commands,
                        &kit.disc,
                        &water,
                        Transform::from_translation(to_world(b.0, b.1, 0.041))
                            .with_rotation(flat)
                            .with_scale(Vec3::splat(9.0)),
                    );
                }
            }
            part(
                &mut commands,
                &kit.disc,
                &water,
                Transform::from_translation(to_world(level.start.0, level.start.1, 0.042))
                    .with_rotation(flat)
                    .with_scale(Vec3::splat(24.0)),
            );
            for s in &level.shrines {
                part(
                    &mut commands,
                    &kit.disc,
                    &water,
                    Transform::from_translation(to_world(s.x, s.y, 0.042))
                        .with_rotation(flat)
                        .with_scale(Vec3::splat(s.r + 7.0)),
                );
            }
        }
        Season::Summer => {
            let paddy = materials.add(StandardMaterial {
                base_color: Color::srgb(0.02, 0.05, 0.07),
                perceptual_roughness: 0.05,
                reflectance: 0.9,
                ..default()
            });
            for py in 0..11u16 {
                for px in 0..11u16 {
                    let (x, y) = (14.0 + f32::from(px) * 26.0, 14.0 + f32::from(py) * 26.0);
                    part(
                        &mut commands,
                        &kit.flat,
                        &paddy,
                        Transform::from_translation(to_world(x + 12.0, y + 12.0, 0.03))
                            .with_rotation(flat)
                            .with_scale(Vec3::new(23.0, 23.0, 1.0)),
                    );
                }
            }
        }
        _ => {}
    }
    // trees of the season
    let trunk = plain(&mut materials, Color::srgb(0.28, 0.18, 0.12), 0.9);
    let crowns: Vec<Handle<StandardMaterial>> = match season {
        Season::Spring => vec![
            lit(
                &mut materials,
                Color::srgb(1.0, 0.75, 0.85),
                LinearRgba::rgb(0.15, 0.06, 0.09),
            ),
            lit(
                &mut materials,
                Color::srgb(0.98, 0.84, 0.9),
                LinearRgba::rgb(0.15, 0.08, 0.1),
            ),
        ],
        Season::Summer => vec![
            plain(&mut materials, Color::srgb(0.03, 0.09, 0.05), 0.9),
            plain(&mut materials, Color::srgb(0.02, 0.07, 0.06), 0.9),
        ],
        Season::Autumn => vec![
            lit(
                &mut materials,
                Color::srgb(0.85, 0.18, 0.06),
                LinearRgba::rgb(0.08, 0.01, 0.0),
            ),
            lit(
                &mut materials,
                Color::srgb(0.95, 0.5, 0.1),
                LinearRgba::rgb(0.08, 0.03, 0.0),
            ),
            lit(
                &mut materials,
                Color::srgb(0.9, 0.72, 0.2),
                LinearRgba::rgb(0.06, 0.04, 0.0),
            ),
        ],
        Season::Winter => vec![kit.white.clone()],
    };
    for (k, t) in level.trees.iter().enumerate() {
        let h = t.r * 2.2 + 4.0;
        let base = to_world(t.x, t.y, 0.0);
        let crown = &crowns[k % crowns.len()];
        match season {
            Season::Summer => {
                // dark cedars
                part(
                    &mut commands,
                    &kit.cylinder,
                    &trunk,
                    Transform::from_translation(base + Vec3::Y * 2.0)
                        .with_scale(Vec3::new(0.8, 4.0, 0.8)),
                );
                for tier in 0..3u16 {
                    let f = f32::from(tier);
                    part(
                        &mut commands,
                        &kit.cone,
                        crown,
                        Transform::from_translation(base + Vec3::Y * (3.5 + f * h * 0.28))
                            .with_scale(Vec3::new(
                                t.r * (2.4 - f * 0.55),
                                h * 0.45,
                                t.r * (2.4 - f * 0.55),
                            )),
                    );
                }
            }
            Season::Winter => {
                part(
                    &mut commands,
                    &kit.cylinder,
                    &trunk,
                    Transform::from_translation(base + Vec3::Y * h * 0.45).with_scale(Vec3::new(
                        0.9,
                        h * 0.9,
                        0.9,
                    )),
                );
                for b in 0..4u16 {
                    let a = f32::from(b) * 1.7 + t.x;
                    let up = h * (0.45 + f32::from(b) * 0.12);
                    let arm = Vec3::new(a.cos(), 0.0, a.sin());
                    part(
                        &mut commands,
                        &kit.cube,
                        &trunk,
                        Transform::from_translation(base + Vec3::Y * up + arm * t.r * 0.45)
                            .with_rotation(Quat::from_rotation_y(-a) * Quat::from_rotation_z(0.5))
                            .with_scale(Vec3::new(t.r * 0.95, 0.3, 0.3)),
                    );
                    part(
                        &mut commands,
                        &kit.sphere,
                        crown,
                        Transform::from_translation(base + Vec3::Y * (up + 0.5) + arm * t.r * 0.8)
                            .with_scale(Vec3::new(1.4, 0.5, 1.4)),
                    );
                }
            }
            _ => {
                part(
                    &mut commands,
                    &kit.cylinder,
                    &trunk,
                    Transform::from_translation(base + Vec3::Y * h * 0.3).with_scale(Vec3::new(
                        0.9,
                        h * 0.6,
                        0.9,
                    )),
                );
                for c in 0..4u16 {
                    let a = f32::from(c) * 1.9 + t.y;
                    let off = Vec3::new(a.cos(), 0.0, a.sin()) * t.r * 0.45;
                    let s = t.r * (1.3 - f32::from(c) * 0.12);
                    part(
                        &mut commands,
                        &kit.sphere,
                        crown,
                        Transform::from_translation(
                            base + off + Vec3::Y * (h * 0.62 + f32::from(c % 2) * 1.2),
                        )
                        .with_scale(Vec3::new(s * 1.6, s * 1.1, s * 1.6)),
                    );
                }
            }
        }
    }
    // shrines: a precinct ring, a torii facing the way in, a small shrine_hall
    for (si, s) in level.shrines.iter().enumerate() {
        let c = to_world(s.x, s.y, 0.0);
        let route = &level.routes[si];
        let from = route[route.len().saturating_sub(2)];
        let ang = (s.y - from.1).atan2(s.x - from.0);
        let inward = Vec3::new(ang.cos(), 0.0, ang.sin());
        let side = Vec3::new(-inward.z, 0.0, inward.x);
        let gate = c - inward * (s.r - 1.0);
        let rot = Quat::from_rotation_y(-ang - FRAC_PI_2);
        for sgn in [-1.0f32, 1.0] {
            part(
                &mut commands,
                &kit.cylinder,
                &kit.vermilion,
                Transform::from_translation(gate + side * 4.0 * sgn + Vec3::Y * 4.0)
                    .with_scale(Vec3::new(0.9, 8.0, 0.9)),
            );
        }
        part(
            &mut commands,
            &kit.cube,
            &kit.black,
            Transform::from_translation(gate + Vec3::Y * 8.4)
                .with_rotation(rot)
                .with_scale(Vec3::new(12.0, 0.7, 1.3)),
        );
        part(
            &mut commands,
            &kit.cube,
            &kit.vermilion,
            Transform::from_translation(gate + Vec3::Y * 7.7)
                .with_rotation(rot)
                .with_scale(Vec3::new(11.0, 0.6, 1.0)),
        );
        part(
            &mut commands,
            &kit.cube,
            &kit.vermilion,
            Transform::from_translation(gate + Vec3::Y * 6.2)
                .with_rotation(rot)
                .with_scale(Vec3::new(9.6, 0.45, 0.6)),
        );
        // the shrine_hall at the back of the precinct
        let shrine_hall = c + inward * (s.r * 0.55);
        part(
            &mut commands,
            &kit.cube,
            &kit.stone,
            Transform::from_translation(shrine_hall + Vec3::Y * 0.4)
                .with_rotation(rot)
                .with_scale(Vec3::new(7.0, 0.8, 5.0)),
        );
        part(
            &mut commands,
            &kit.cube,
            &kit.vermilion,
            Transform::from_translation(shrine_hall + Vec3::Y * 2.2)
                .with_rotation(rot)
                .with_scale(Vec3::new(5.0, 2.8, 3.4)),
        );
        part(
            &mut commands,
            &kit.cube,
            &kit.black,
            Transform::from_translation(shrine_hall + Vec3::Y * 4.1)
                .with_rotation(rot * Quat::from_rotation_x(FRAC_PI_2 / 2.0))
                .with_scale(Vec3::new(6.6, 2.8, 2.8)),
        );
        // precinct ring and its glow (brightens while held, blazes when awake)
        part(
            &mut commands,
            &kit.ring,
            &kit.stone,
            Transform::from_translation(c + Vec3::Y * 0.06)
                .with_rotation(flat)
                .with_scale(Vec3::splat(s.r)),
        );
        let glow = materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.85, 0.5, 0.25),
            emissive: LinearRgba::BLACK,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        commands.spawn((
            ValleyPart,
            ShrineGlow(si),
            Mesh3d(kit.disc.clone()),
            MeshMaterial3d(glow),
            Transform::from_translation(c + Vec3::Y * 0.08)
                .with_rotation(flat)
                .with_scale(Vec3::splat(s.r * 0.98)),
        ));
        commands.spawn((
            ValleyPart,
            ShrineGlow(si),
            PointLight {
                color: Color::srgb(1.0, 0.8, 0.45),
                intensity: 0.0,
                range: 45.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(c + Vec3::Y * 9.0),
        ));
    }
    spawn_creatures(&mut commands, &kit, &valley, &mut meshes, &mut materials);
    let hawk = meshes.add(Cuboid::new(5.0, 0.8, 1.8));
    for k in 0..g.hawks.len() {
        commands.spawn((
            ValleyPart,
            HawkView(k),
            Mesh3d(hawk.clone()),
            MeshMaterial3d(kit.hawk.clone()),
            Transform::from_translation(Vec3::new(0.0, 14.0, 0.0)),
        ));
    }
    // three charm slots, shown only when the charm is there
    for slot in 0..g.level.max_charms {
        for kind in [CharmKind::Lantern, CharmKind::Wind, CharmKind::Fear] {
            spawn_charm(&mut commands, &kit, slot, kind);
        }
    }
    // the kodama: a small white spirit with dark eyes
    commands
        .spawn((
            ValleyPart,
            SpiritView,
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Mesh3d(kit.sphere.clone()),
                MeshMaterial3d(kit.spirit.clone()),
                Transform::from_scale(Vec3::new(2.2, 2.6, 2.2)),
            ));
            for sgn in [-1.0f32, 1.0] {
                p.spawn((
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.black.clone()),
                    Transform::from_xyz(0.45 * sgn, 0.35, 1.0).with_scale(Vec3::splat(0.35)),
                ));
            }
            p.spawn((
                PointLight {
                    color: Color::srgb(0.8, 1.0, 0.9),
                    intensity: 30_000.0,
                    range: 14.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 2.0, 0.0),
            ));
        });
    // petals, leaves, snow
    let drift_mat = match season {
        Season::Spring => Some(lit(
            &mut materials,
            Color::srgb(1.0, 0.8, 0.88),
            LinearRgba::rgb(0.3, 0.15, 0.2),
        )),
        Season::Autumn => Some(lit(
            &mut materials,
            Color::srgb(0.9, 0.3, 0.08),
            LinearRgba::rgb(0.1, 0.02, 0.0),
        )),
        Season::Winter => Some(lit(
            &mut materials,
            Color::WHITE,
            LinearRgba::rgb(0.4, 0.4, 0.45),
        )),
        Season::Summer => None,
    };
    if let Some(m) = drift_mat {
        let mesh = if season == Season::Winter {
            kit.sphere.clone()
        } else {
            kit.flat.clone()
        };
        for k in 0..DRIFTERS {
            commands.spawn((
                ValleyPart,
                Drifter(u32::try_from(k).unwrap_or(0)),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(m.clone()),
                Transform::default(),
            ));
        }
    }
}

#[allow(clippy::too_many_lines)]
fn spawn_charm(commands: &mut Commands, kit: &Kit, slot: usize, kind: CharmKind) {
    let flat = Quat::from_rotation_x(-FRAC_PI_2);
    commands
        .spawn((
            ValleyPart,
            CharmView(slot, kind),
            Transform::default(),
            Visibility::Hidden,
        ))
        .with_children(|p| match kind {
            CharmKind::Lantern => {
                p.spawn((
                    Mesh3d(kit.cylinder.clone()),
                    MeshMaterial3d(kit.black.clone()),
                    Transform::from_xyz(0.0, 2.5, 0.0).with_scale(Vec3::new(0.25, 5.0, 0.25)),
                ));
                p.spawn((
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.lamp.clone()),
                    Transform::from_xyz(0.0, 5.6, 0.0).with_scale(Vec3::new(1.8, 2.4, 1.8)),
                ));
                p.spawn((
                    Mesh3d(kit.cylinder.clone()),
                    MeshMaterial3d(kit.black.clone()),
                    Transform::from_xyz(0.0, 6.9, 0.0).with_scale(Vec3::new(1.1, 0.25, 1.1)),
                ));
                p.spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.75, 0.4),
                        intensity: 400_000.0,
                        range: 40.0,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 5.6, 0.0),
                ));
            }
            CharmKind::Wind => {
                // the strip it blows over, and a pole with a streamer
                p.spawn((
                    Mesh3d(kit.flat.clone()),
                    MeshMaterial3d(kit.wind.clone()),
                    Transform::from_xyz(WIND_LENGTH / 2.0, 0.2, 0.0)
                        .with_rotation(flat)
                        .with_scale(Vec3::new(WIND_LENGTH, WIND_HALF_WIDTH * 2.0, 1.0)),
                ));
                for k in 0..5u16 {
                    let x = 8.0 + f32::from(k) * 12.0;
                    p.spawn((
                        Mesh3d(kit.cube.clone()),
                        MeshMaterial3d(kit.paper.clone()),
                        Transform::from_xyz(x, 0.3, 0.0)
                            .with_rotation(Quat::from_rotation_y(0.6))
                            .with_scale(Vec3::new(3.0, 0.15, 0.5)),
                    ));
                    p.spawn((
                        Mesh3d(kit.cube.clone()),
                        MeshMaterial3d(kit.paper.clone()),
                        Transform::from_xyz(x, 0.3, 0.0)
                            .with_rotation(Quat::from_rotation_y(-0.6))
                            .with_scale(Vec3::new(3.0, 0.15, 0.5)),
                    ));
                }
                p.spawn((
                    Mesh3d(kit.cylinder.clone()),
                    MeshMaterial3d(kit.black.clone()),
                    Transform::from_xyz(0.0, 3.5, 0.0).with_scale(Vec3::new(0.25, 7.0, 0.25)),
                ));
                p.spawn((
                    Mesh3d(kit.cube.clone()),
                    MeshMaterial3d(kit.paper.clone()),
                    Transform::from_xyz(2.2, 6.4, 0.0).with_scale(Vec3::new(4.4, 1.0, 0.1)),
                ));
            }
            CharmKind::Fear => {
                p.spawn((
                    Mesh3d(kit.ring.clone()),
                    MeshMaterial3d(kit.fear_ring.clone()),
                    Transform::from_xyz(0.0, 0.2, 0.0)
                        .with_rotation(flat)
                        .with_scale(Vec3::splat(FEAR_RANGE)),
                ));
                p.spawn((
                    Mesh3d(kit.cylinder.clone()),
                    MeshMaterial3d(kit.black.clone()),
                    Transform::from_xyz(0.0, 2.5, 0.0).with_scale(Vec3::new(0.3, 5.0, 0.3)),
                ));
                p.spawn((
                    Mesh3d(kit.cylinder.clone()),
                    MeshMaterial3d(kit.oni.clone()),
                    Transform::from_xyz(0.0, 6.0, 0.0)
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                        .with_scale(Vec3::new(3.6, 0.5, 4.2)),
                ));
                for sgn in [-1.0f32, 1.0] {
                    p.spawn((
                        Mesh3d(kit.cone.clone()),
                        MeshMaterial3d(kit.white.clone()),
                        Transform::from_xyz(1.2 * sgn, 8.3, 0.0)
                            .with_rotation(Quat::from_rotation_z(-0.35 * sgn))
                            .with_scale(Vec3::new(0.6, 1.6, 0.6)),
                    ));
                    p.spawn((
                        Mesh3d(kit.sphere.clone()),
                        MeshMaterial3d(kit.lamp.clone()),
                        Transform::from_xyz(0.7 * sgn, 6.5, 0.3).with_scale(Vec3::splat(0.5)),
                    ));
                }
            }
        });
}

#[allow(clippy::too_many_lines)]
fn spawn_creatures(
    commands: &mut Commands,
    kit: &Kit,
    valley: &Valley,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let g = &valley.garden;
    let n = g.px.len();
    match g.level.season {
        Season::Spring => {
            let body = meshes.add(Cuboid::new(1.9, 0.35, 0.7));
            let tints = [
                lit(
                    materials,
                    Color::srgb(1.0, 0.45, 0.1),
                    LinearRgba::rgb(0.2, 0.06, 0.0),
                ),
                lit(
                    materials,
                    Color::srgb(0.98, 0.97, 0.94),
                    LinearRgba::rgb(0.1, 0.1, 0.1),
                ),
                lit(
                    materials,
                    Color::srgb(0.9, 0.12, 0.1),
                    LinearRgba::rgb(0.15, 0.0, 0.0),
                ),
                lit(
                    materials,
                    Color::srgb(1.0, 0.8, 0.2),
                    LinearRgba::rgb(0.15, 0.1, 0.0),
                ),
            ];
            for i in 0..n {
                commands.spawn((
                    ValleyPart,
                    Creature {
                        index: i,
                        height: 0.18,
                    },
                    Mesh3d(body.clone()),
                    MeshMaterial3d(tints[i % tints.len()].clone()),
                    Transform::from_translation(to_world(g.px[i], g.py[i], 0.18)),
                ));
            }
        }
        Season::Summer => {
            let dot = meshes.add(Sphere::new(0.32));
            for i in 0..n {
                let band = u16::try_from(i % 9).unwrap_or(0);
                commands.spawn((
                    ValleyPart,
                    Creature {
                        index: i,
                        height: 0.8 + f32::from(band) * 0.3,
                    },
                    Glow(false),
                    Mesh3d(dot.clone()),
                    MeshMaterial3d(kit.firefly_off.clone()),
                    Transform::from_translation(to_world(g.px[i], g.py[i], 1.0)),
                ));
            }
        }
        Season::Autumn => {
            let dash = meshes.add(Cuboid::new(1.6, 0.3, 0.55));
            let tints = [
                plain(materials, Color::srgb(0.07, 0.06, 0.08), 0.6),
                plain(materials, Color::srgb(0.12, 0.1, 0.12), 0.6),
            ];
            for i in 0..n {
                let band = u16::try_from(i % 9).unwrap_or(0);
                commands.spawn((
                    ValleyPart,
                    Creature {
                        index: i,
                        height: 5.0 + f32::from(band) * 0.5,
                    },
                    Mesh3d(dash.clone()),
                    MeshMaterial3d(tints[i % 2].clone()),
                    Transform::from_translation(to_world(g.px[i], g.py[i], 6.0)),
                ));
            }
        }
        Season::Winter => {
            let red = lit(
                materials,
                Color::srgb(0.9, 0.05, 0.05),
                LinearRgba::rgb(0.5, 0.0, 0.0),
            );
            for i in 0..n {
                commands
                    .spawn((
                        ValleyPart,
                        Creature {
                            index: i,
                            height: 0.0,
                        },
                        Transform::from_translation(to_world(g.px[i], g.py[i], 0.0)),
                        Visibility::default(),
                    ))
                    .with_children(|c| {
                        // legs, body, black tail feathers, neck, head with its red crown
                        c.spawn((
                            Mesh3d(kit.cylinder.clone()),
                            MeshMaterial3d(kit.black.clone()),
                            Transform::from_xyz(0.0, 0.7, 0.0).with_scale(Vec3::new(0.1, 1.4, 0.1)),
                        ));
                        c.spawn((
                            Mesh3d(kit.sphere.clone()),
                            MeshMaterial3d(kit.white.clone()),
                            Transform::from_xyz(0.0, 1.7, 0.0).with_scale(Vec3::new(1.8, 0.9, 0.9)),
                        ));
                        c.spawn((
                            Mesh3d(kit.cube.clone()),
                            MeshMaterial3d(kit.black.clone()),
                            Transform::from_xyz(-0.95, 1.65, 0.0)
                                .with_scale(Vec3::new(0.6, 0.4, 0.7)),
                        ));
                        c.spawn((
                            Mesh3d(kit.cylinder.clone()),
                            MeshMaterial3d(kit.black.clone()),
                            Transform::from_xyz(0.95, 2.4, 0.0)
                                .with_rotation(Quat::from_rotation_z(-0.35))
                                .with_scale(Vec3::new(0.16, 1.4, 0.16)),
                        ));
                        c.spawn((
                            Mesh3d(kit.sphere.clone()),
                            MeshMaterial3d(kit.white.clone()),
                            Transform::from_xyz(1.2, 3.1, 0.0).with_scale(Vec3::splat(0.4)),
                        ));
                        c.spawn((
                            Mesh3d(kit.sphere.clone()),
                            MeshMaterial3d(red.clone()),
                            Transform::from_xyz(1.2, 3.3, 0.0).with_scale(Vec3::splat(0.22)),
                        ));
                    });
            }
        }
    }
}

/// Copy positions and headings into transforms; taken creatures vanish.
fn sync_creatures(time: Res<Time>, valley: Res<Valley>, mut q: Query<(&Creature, &mut Transform)>) {
    let g = &valley.garden;
    let t = time.elapsed_secs();
    let summer = g.level.season == Season::Summer;
    for (c, mut tr) in &mut q {
        let i = c.index;
        if i >= g.px.len() || !g.alive[i] {
            tr.scale = Vec3::ZERO;
            continue;
        }
        let bob = if summer {
            (t * 1.7 + i as f32 * 0.37).sin() * 0.4
        } else {
            0.0
        };
        tr.translation = to_world(g.px[i], g.py[i], c.height + bob);
        if g.vx[i].hypot(g.vy[i]) > 0.2 {
            tr.rotation = Quat::from_rotation_y((-g.vy[i]).atan2(g.vx[i]));
        }
        tr.scale = Vec3::ONE;
    }
}

/// Fireflies flash on their own clocks: swap to the lit look only when it changes.
fn sync_fireflies(
    kit: Res<Kit>,
    valley: Res<Valley>,
    mut q: Query<(&Creature, &mut Glow, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let g = &valley.garden;
    for (c, mut glow, mut mat) in &mut q {
        if c.index >= g.phase.len() {
            continue;
        }
        let on = g.lit(c.index);
        if on != glow.0 {
            glow.0 = on;
            mat.0 = if on {
                kit.firefly_on.clone()
            } else {
                kit.firefly_off.clone()
            };
        }
    }
}

fn sync_hawks(valley: Res<Valley>, mut q: Query<(&HawkView, &mut Transform)>) {
    for (h, mut t) in &mut q {
        if let Some(k) = valley.garden.hawks.get(h.0) {
            t.translation = to_world(k.x, k.y, 14.0);
            t.rotation = Quat::from_rotation_y((-k.vy).atan2(k.vx));
        }
    }
}

fn sync_charms(valley: Res<Valley>, mut q: Query<(&CharmView, &mut Transform, &mut Visibility)>) {
    let charms = &valley.garden.charms;
    for (v, mut t, mut vis) in &mut q {
        match charms.get(v.0) {
            Some(c) if c.kind == v.1 => {
                *vis = Visibility::Inherited;
                t.translation = to_world(c.x, c.y, 0.0);
                t.rotation = Quat::from_rotation_y((-c.dir.1).atan2(c.dir.0));
            }
            _ => *vis = Visibility::Hidden,
        }
    }
}

/// A shrine brightens while it is held and blazes once awake.
fn sync_shrines(
    valley: Res<Valley>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut discs: Query<(&ShrineGlow, &MeshMaterial3d<StandardMaterial>)>,
    mut lights: Query<(&ShrineGlow, &mut PointLight)>,
) {
    let g = &valley.garden;
    let level_of = |i: usize| -> f32 {
        if g.awake.get(i).copied().unwrap_or(false) {
            1.0
        } else {
            let h = g.hold.get(i).copied().unwrap_or(0);
            0.5 * f32::from(u16::try_from(h.min(WAKE_STEPS)).unwrap_or(0))
                / f32::from(u16::try_from(WAKE_STEPS).unwrap_or(1))
        }
    };
    for (s, m) in &mut discs {
        if let Some(mut mat) = materials.get_mut(&m.0) {
            let k = level_of(s.0);
            mat.emissive = LinearRgba::rgb(9.0 * k, 6.5 * k, 2.5 * k);
            mat.base_color = Color::srgba(1.0, 0.85, 0.5, 0.15 + 0.45 * k);
        }
    }
    for (s, mut l) in &mut lights {
        l.intensity = 1_500_000.0 * level_of(s.0);
    }
}

/// The spirit floats where the player moves it (over the lantern in autoplay).
fn sync_spirit(
    time: Res<Time>,
    valley: Res<Valley>,
    spirit: Res<Spirit>,
    auto: Option<Res<KodamaAutoplay>>,
    mut q: Query<&mut Transform, With<SpiritView>>,
) {
    let (x, y) = if auto.is_some() {
        valley
            .garden
            .charms
            .iter()
            .find(|c| c.kind == CharmKind::Lantern)
            .map_or(valley.garden.level.start, |c| (c.x + 4.0, c.y + 4.0))
    } else {
        (spirit.x, spirit.y)
    };
    let bob = (time.elapsed_secs() * 2.0).sin() * 0.6;
    for mut t in &mut q {
        t.translation = to_world(x, y, 9.0 + bob);
        t.rotation = Quat::from_rotation_y((-spirit.dir.1).atan2(spirit.dir.0) + FRAC_PI_2);
    }
}

/// Petals, leaves or snow drifting through the view, blown by the season's wind.
#[allow(clippy::many_single_char_names)]
fn drift(
    time: Res<Time>,
    valley: Res<Valley>,
    cam: Query<&Transform, (With<MainCam>, Without<Drifter>)>,
    mut q: Query<(&Drifter, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    let season = valley.garden.level.season;
    let gust = valley.garden.level.gust;
    let wind = Vec3::new(2.0 + gust.0 * 2.5, 0.0, 1.0 + gust.1 * 2.5);
    let Some(focus) = cam.iter().next().map(|c| {
        let f = c.forward();
        c.translation + Vec3::new(f.x, 0.0, f.z) * 60.0
    }) else {
        return;
    };
    let fall = if season == Season::Winter { 4.0 } else { 2.2 };
    let size = if season == Season::Winter { 0.35 } else { 0.7 };
    for (d, mut tr) in &mut q {
        let k = d.0 as f32;
        let h1 = (k * 12.9898).sin() * 43_758.547;
        let h2 = (k * 78.233).sin() * 12_345.679;
        let (u, v) = (h1.fract().abs(), h2.fract().abs());
        let span = 40.0;
        let life = span / fall;
        let age = (t + u * life) % life;
        let y = span - age * fall;
        let x = (u - 0.5) * 220.0 + wind.x * age + (t * 0.7 + k).sin() * 2.0;
        let z = (v - 0.5) * 220.0 + wind.z * age;
        tr.translation = Vec3::new(focus.x + x, y, focus.z + z);
        tr.rotation = Quat::from_euler(EulerRot::XYZ, t * 1.3 + k, t * 0.9 + k * 2.0, 0.0);
        tr.scale = Vec3::splat(size);
    }
}

/// Follow the creatures (and the lantern) from above, or show the whole valley (C).
fn camera_rig(
    time: Res<Time>,
    valley: Res<Valley>,
    mode: Res<CamMode>,
    mut cam: Query<&mut Transform, With<MainCam>>,
) {
    let g = &valley.garden;
    let (focus, offset) = if mode.overview {
        (Vec3::ZERO, Vec3::new(0.0, 300.0, 210.0))
    } else {
        let (cx, cy) = g.centroid();
        let (fx, fy) = g
            .charms
            .iter()
            .find(|c| c.kind == CharmKind::Lantern)
            .map_or((cx, cy), |c| (cx * 0.6 + c.x * 0.4, cy * 0.6 + c.y * 0.4));
        (to_world(fx, fy, 0.0), Vec3::new(0.0, 105.0, 80.0))
    };
    let k = 1.0 - (-1.8 * time.delta_secs()).exp();
    for mut t in &mut cam {
        let target = focus + offset;
        t.translation = t.translation.lerp(target, k);
        let look = t.translation - offset;
        t.look_at(look, Vec3::Y);
    }
}

/// Arrows or WASD move the spirit; 1 sets a lantern, 2 a wind charm blowing the way
/// the spirit last moved, 3 an oni mask (when all charms stand, the nearest one of
/// that kind is moved instead); X picks up the nearest charm; C toggles the overview.
fn keyboard(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    valley: Res<Valley>,
    mut spirit: ResMut<Spirit>,
    mut mode: ResMut<CamMode>,
    auto: Option<Res<KodamaAutoplay>>,
) {
    if keys.just_pressed(KeyCode::KeyC) {
        mode.overview = !mode.overview;
    }
    if auto.is_some() {
        return;
    }
    let held = |a: KeyCode, b: KeyCode| keys.pressed(a) || keys.pressed(b);
    let mut dir = Vec2::ZERO;
    if held(KeyCode::ArrowUp, KeyCode::KeyW) {
        dir.y -= 1.0;
    }
    if held(KeyCode::ArrowDown, KeyCode::KeyS) {
        dir.y += 1.0;
    }
    if held(KeyCode::ArrowLeft, KeyCode::KeyA) {
        dir.x -= 1.0;
    }
    if held(KeyCode::ArrowRight, KeyCode::KeyD) {
        dir.x += 1.0;
    }
    if dir != Vec2::ZERO {
        let d = dir.normalize();
        spirit.dir = (d.x, d.y);
        spirit.x = (spirit.x + d.x * SPIRIT_SPEED * time.delta_secs()).clamp(2.0, ARENA - 2.0);
        spirit.y = (spirit.y + d.y * SPIRIT_SPEED * time.delta_secs()).clamp(2.0, ARENA - 2.0);
    }
    let g = &valley.garden;
    let nearest = |kind: Option<CharmKind>| {
        g.charms
            .iter()
            .enumerate()
            .filter(|(_, c)| kind.is_none_or(|k| c.kind == k))
            .map(|(i, c)| (i, (c.x - spirit.x).hypot(c.y - spirit.y)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    };
    let set = |kind: CharmKind| -> Order {
        let charm = Charm {
            kind,
            x: spirit.x,
            y: spirit.y,
            dir: spirit.dir,
        };
        if g.charms.len() < g.level.max_charms {
            Order::Place(charm)
        } else {
            nearest(Some(kind)).map_or(Order::None, |(i, _)| {
                Order::Move(i, spirit.x, spirit.y, spirit.dir)
            })
        }
    };
    if keys.just_pressed(KeyCode::Digit1) {
        spirit.order = set(CharmKind::Lantern);
    } else if keys.just_pressed(KeyCode::Digit2) {
        spirit.order = set(CharmKind::Wind);
    } else if keys.just_pressed(KeyCode::Digit3) {
        spirit.order = set(CharmKind::Fear);
    } else if keys.just_pressed(KeyCode::KeyX) {
        if let Some((i, d)) = nearest(None) {
            if d < 20.0 {
                spirit.order = Order::Remove(i);
            }
        }
    }
}

/// Valley, season, shrines, creatures and charms in the window title.
fn title(
    valley: Res<Valley>,
    auto: Option<Res<KodamaAutoplay>>,
    mut windows: Query<&mut Window>,
    mut last: Local<u32>,
) {
    let g = &valley.garden;
    let s = g.stats();
    let stamp = s.tick / 15 + valley.index as u32 * 100_000;
    if stamp == *last && !valley.is_changed() {
        return;
    }
    *last = stamp;
    let level = &g.level;
    let first = (0..g.awake.len()).find(|i| !g.awake[*i]);
    let hold = first.map_or(String::new(), |i| {
        let (n, sync) = g.census(i);
        let pct = g.hold[i] * 100 / WAKE_STEPS;
        if level.season == Season::Summer {
            format!(
                " | shrine {}: {n}/{} in, flashing together {:.0}%, held {pct}%",
                i + 1,
                g.needed(),
                sync * 100.0
            )
        } else {
            format!(" | shrine {}: {n}/{} in, held {pct}%", i + 1, g.needed())
        }
    });
    let state = if valley.won {
        " | the forest is awake".to_string()
    } else if valley.ended_for.is_some() {
        if s.won {
            " | awake".to_string()
        } else {
            " | night fell, again".to_string()
        }
    } else {
        String::new()
    };
    let text = format!(
        "Kodama | {} {}/{}: {} | shrines {}/{}{hold} | {} {} | charms {}/{} (1 lantern, 2 wind, 3 oni, X) | {:.0} s{state}{}",
        level.season.name(),
        valley.index % 4 + 1,
        4,
        level.name,
        s.awake,
        s.shrines,
        s.alive,
        level.season.creature(),
        g.charms.len(),
        level.max_charms,
        s.tick as f32 / 60.0,
        if auto.is_some() { " | autoplay" } else { "" }
    );
    for mut w in &mut windows {
        if w.title != text {
            w.title.clone_from(&text);
        }
    }
}

/// Left click: the spirit flies to that spot. Right click: pick up the nearest charm.
#[allow(clippy::needless_pass_by_value)]
fn click(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<MainCam>>,
    valley: Res<Valley>,
    mut spirit: ResMut<Spirit>,
    auto: Option<Res<KodamaAutoplay>>,
) {
    if auto.is_some()
        || !(buttons.just_pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Right))
    {
        return;
    }
    let Some(cursor) = windows.iter().next().and_then(Window::cursor_position) else {
        return;
    };
    let Some((cam, gt)) = cams.iter().next() else {
        return;
    };
    let Ok(ray) = cam.viewport_to_world(gt, cursor) else {
        return;
    };
    let Some(d) = ray.intersect_plane(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y)) else {
        return;
    };
    let p = ray.get_point(d);
    let (x, y) = (
        (p.x + HALF).clamp(2.0, ARENA - 2.0),
        (p.z + HALF).clamp(2.0, ARENA - 2.0),
    );
    if buttons.just_pressed(MouseButton::Left) {
        let (dx, dy) = (x - spirit.x, y - spirit.y);
        let len = dx.hypot(dy);
        if len > 0.5 {
            spirit.dir = (dx / len, dy / len);
        }
        spirit.x = x;
        spirit.y = y;
    } else if let Some((i, dist)) = valley
        .garden
        .charms
        .iter()
        .enumerate()
        .map(|(i, c)| (i, (c.x - x).hypot(c.y - y)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
    {
        if dist < 25.0 {
            spirit.order = Order::Remove(i);
        }
    }
}

/// The on-screen panel: the valley, its shrines, the creature's rule, the controls.
#[allow(clippy::needless_pass_by_value, clippy::format_push_string)]
fn hud(
    valley: Res<Valley>,
    auto: Option<Res<KodamaAutoplay>>,
    hud: Option<ResMut<Hud>>,
    mut last: Local<u32>,
) {
    let Some(mut hud) = hud else { return };
    let g = &valley.garden;
    let s = g.stats();
    let stamp = s.tick / 10 + valley.index as u32 * 100_000 + valley.attempt * 10_000_000;
    if stamp == *last && !valley.is_changed() && !hud.is_added() {
        return;
    }
    *last = stamp;
    let level = &g.level;
    let season = level.season;
    let rule = match season {
        Season::Spring => "Koi only swim in the river and its ponds: lead them along it.",
        Season::Summer => "Fireflies must flash together in a shrine; a lantern is a steady beat they fall in with.",
        Season::Autumn => "Hawks hunt the flock. An oni mask keeps them away.",
        Season::Winter => "Cranes count only in pairs, and the blizzard pushes everything downwind.",
    };
    let mut status = format!("Shrines awake {} of {}", s.awake, s.shrines);
    if let Some(i) = (0..g.awake.len()).find(|i| !g.awake[*i]) {
        let (n, sync) = g.census(i);
        status.push_str(&format!(
            "\nShrine {}: {n} of {} {} inside, held {}%",
            i + 1,
            g.needed(),
            season.creature(),
            g.hold[i] * 100 / WAKE_STEPS
        ));
        if season == Season::Summer {
            status.push_str(&format!(
                ", flashing together {:.0}% (needs 70%)",
                sync * 100.0
            ));
        }
    }
    let left = level.time_limit.saturating_sub(s.tick) / 60;
    status.push_str(&format!(
        "\n{} {} left{}   Charms {} of {}   Night falls in {left} s",
        s.alive,
        season.creature(),
        if s.eaten > 0 {
            format!(" ({} taken)", s.eaten)
        } else {
            String::new()
        },
        g.charms.len(),
        level.max_charms
    ));
    status.push_str(&format!("\n{rule}"));
    let card = match valley.ended_for {
        Some(t) if t < VALLEY_PAUSE => Some(if valley.won {
            "The forest is awake.\nAll sixteen valleys, all four seasons.".to_string()
        } else if s.won {
            format!("{} is awake.", level.name)
        } else {
            format!("Night falls on {}.\nThe valley begins again.", level.name)
        }),
        _ if s.tick < 240 && auto.is_none() => Some(format!(
            "{}: {}\nWake every shrine. {rule}\nSet a lantern (1 or A) near the creatures and walk it on, a little at a time.",
            season.name(),
            level.name
        )),
        _ => None,
    };
    let new = Hud {
        title: format!(
            "Kodama   {} {}/4: {}",
            season.name(),
            valley.index % 4 + 1,
            level.name
        ),
        status,
        help: if auto.is_some() {
            "Autoplay: the scripted spirit plays   C/Select: camera".to_string()
        } else {
            "Arrows/WASD or stick, or click: move the spirit   1/A: lantern   2/X: wind   3/Y: oni mask   X/B or right click: pick up   C/Select: camera".to_string()
        },
        card,
    };
    if *hud != new {
        *hud = new;
    }
}
