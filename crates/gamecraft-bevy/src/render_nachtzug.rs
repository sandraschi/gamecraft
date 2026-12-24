//! Nachtzug rendering and input (feature `render`).
//!
//! A stylised night map of Austria and its neighbours: dark land under a moon,
//! snowy peaks in the Alps, the Danube and Lake Constance faintly lit, every city
//! a cluster of warm lights. The night's network is drawn bright: single track as
//! one rail, double track as two, snow sections pale, the lake ferry as a dark
//! water lane. Line points where a loop may go wear a ring; a built loop is a short
//! siding with a green lamp. Trains are strings of cars with lit windows and a
//! headlight, placed from the sim every frame and blended within the minute.
//! Map (x, y) maps to world (x, z), scaled by [`SCALE`].

#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names
)]

use crate::hud::Hud;
use crate::nachtzug::{Dispatch, NachtzugAutoplay, Phase, NIGHT_PAUSE};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use gamecraft_sim::nachtzug::{clock, Class, Kind, Outcome, Pos, CHAPTERS};
use std::f32::consts::FRAC_PI_2;

/// World units per map unit.
pub const SCALE: f32 = 2.0;
const CENTRE: (f32, f32) = (56.0, 38.0);

/// Map, network, trains, camera and keys.
#[derive(Debug, Clone, Copy, Default)]
pub struct NachtzugRenderPlugin;

impl Plugin for NachtzugRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(NachtzugKeysPlugin)
            .insert_resource(ClearColor(Color::srgb(0.01, 0.012, 0.03)))
            .insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.6, 0.7, 1.0),
                brightness: 120.0,
                ..default()
            })
            .init_resource::<Built>()
            .add_systems(Startup, (setup_kit, spawn_world).chain())
            .add_systems(
                Update,
                (
                    build_night,
                    sync_sites,
                    sync_trains,
                    sync_lamps,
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

/// The keyboard controls alone, without a picture (part of [`NachtzugRenderPlugin`]; the
/// playtester uses it headless).
#[derive(Debug, Clone, Copy, Default)]
pub struct NachtzugKeysPlugin;

impl Plugin for NachtzugKeysPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, keyboard.in_set(crate::Controls));
    }
}

/// Which night (and loop set) the network shows.
#[derive(Resource, Debug, Default)]
struct Built(Option<(usize, Vec<usize>)>);

#[derive(Component, Debug)]
struct MainCam;
/// Part of the night's network (rebuilt when the night or its loops change).
#[derive(Component, Debug)]
struct NightPart;
/// The ring on a loop site (node id).
#[derive(Component, Debug)]
struct SiteRing(usize);
/// A train's drawing (service index).
#[derive(Component, Debug)]
struct TrainView(usize);
/// A signal lamp on a line point (node id).
#[derive(Component, Debug)]
struct Lamp(usize);

#[derive(Resource, Debug, Clone)]
struct Kit {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    ring: Handle<Mesh>,
    cone: Handle<Mesh>,
    rail: Handle<StandardMaterial>,
    rail_snow: Handle<StandardMaterial>,
    ferry: Handle<StandardMaterial>,
    city: Handle<StandardMaterial>,
    city_dim: Handle<StandardMaterial>,
    site: Handle<StandardMaterial>,
    cursor: Handle<StandardMaterial>,
    green: Handle<StandardMaterial>,
    red: Handle<StandardMaterial>,
    head: Handle<StandardMaterial>,
    window: Handle<StandardMaterial>,
    express: Handle<StandardMaterial>,
    regio: Handle<StandardMaterial>,
    freight: Handle<StandardMaterial>,
    late: Handle<StandardMaterial>,
}

fn w(x: f32, y: f32, h: f32) -> Vec3 {
    Vec3::new((x - CENTRE.0) * SCALE, h, (y - CENTRE.1) * SCALE)
}

fn glow(m: &mut Assets<StandardMaterial>, c: Color, e: LinearRgba) -> Handle<StandardMaterial> {
    m.add(StandardMaterial {
        base_color: c,
        emissive: e,
        perceptual_roughness: 0.6,
        ..default()
    })
}

fn setup_kit(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut m: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Kit {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(0.5)),
        ring: meshes.add(Annulus::new(0.8, 1.0)),
        cone: meshes.add(Cone {
            radius: 0.5,
            height: 1.0,
        }),
        rail: glow(
            &mut m,
            Color::srgb(0.7, 0.62, 0.45),
            LinearRgba::rgb(0.5, 0.38, 0.18),
        ),
        rail_snow: glow(
            &mut m,
            Color::srgb(0.85, 0.92, 1.0),
            LinearRgba::rgb(0.6, 0.7, 0.9),
        ),
        ferry: glow(
            &mut m,
            Color::srgb(0.1, 0.25, 0.4),
            LinearRgba::rgb(0.08, 0.25, 0.5),
        ),
        city: glow(
            &mut m,
            Color::srgb(1.0, 0.8, 0.45),
            LinearRgba::rgb(7.0, 4.6, 1.6),
        ),
        city_dim: glow(
            &mut m,
            Color::srgb(0.6, 0.45, 0.25),
            LinearRgba::rgb(0.9, 0.55, 0.2),
        ),
        site: glow(
            &mut m,
            Color::srgb(0.3, 0.6, 0.7),
            LinearRgba::rgb(0.15, 0.5, 0.6),
        ),
        cursor: glow(
            &mut m,
            Color::srgb(0.6, 1.0, 1.0),
            LinearRgba::rgb(2.0, 5.0, 5.0),
        ),
        green: glow(
            &mut m,
            Color::srgb(0.3, 1.0, 0.4),
            LinearRgba::rgb(0.6, 5.0, 1.0),
        ),
        red: glow(
            &mut m,
            Color::srgb(1.0, 0.2, 0.15),
            LinearRgba::rgb(5.0, 0.4, 0.3),
        ),
        head: glow(&mut m, Color::WHITE, LinearRgba::rgb(10.0, 9.0, 7.0)),
        window: glow(
            &mut m,
            Color::srgb(1.0, 0.85, 0.55),
            LinearRgba::rgb(3.0, 2.0, 0.8),
        ),
        express: glow(
            &mut m,
            Color::srgb(0.08, 0.12, 0.35),
            LinearRgba::rgb(0.02, 0.04, 0.12),
        ),
        regio: glow(
            &mut m,
            Color::srgb(0.75, 0.1, 0.1),
            LinearRgba::rgb(0.1, 0.01, 0.01),
        ),
        freight: glow(&mut m, Color::srgb(0.3, 0.2, 0.14), LinearRgba::BLACK),
        late: glow(
            &mut m,
            Color::srgb(1.0, 0.1, 0.1),
            LinearRgba::rgb(6.0, 0.3, 0.2),
        ),
    });
}

/// Land, mountains, river, lake, moon, every city's lights: the same for all nights.
#[allow(clippy::too_many_lines)]
fn spawn_world(
    mut commands: Commands,
    kit: Res<Kit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut m: ResMut<Assets<StandardMaterial>>,
) {
    let land = m.add(StandardMaterial {
        base_color: Color::srgb(0.035, 0.045, 0.05),
        perceptual_roughness: 0.95,
        ..default()
    });
    commands.spawn((
        Mesh3d(kit.cube.clone()),
        MeshMaterial3d(land),
        Transform::from_xyz(0.0, -0.6, 0.0).with_scale(Vec3::new(420.0, 1.0, 260.0)),
    ));
    // the Alps: a field of peaks with snowy tips
    let rock = m.add(StandardMaterial {
        base_color: Color::srgb(0.07, 0.075, 0.09),
        perceptual_roughness: 0.9,
        ..default()
    });
    let snow = glow(
        &mut m,
        Color::srgb(0.75, 0.8, 0.9),
        LinearRgba::rgb(0.08, 0.09, 0.12),
    );
    let mut s = 0x2545_F491_4F6C_DD1Du64;
    let mut rnd = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 40) as f32 / 16_777_216.0
    };
    for _ in 0..140 {
        let (x, y) = (-5.0 + rnd() * 80.0, 38.0 + rnd() * 28.0);
        // keep the Inn and Arlberg valley clear
        if y > 44.0 && y < 50.0 && x > 8.0 && x < 34.0 {
            continue;
        }
        let h = 2.0 + rnd() * 4.5;
        let r = 2.2 + rnd() * 2.6;
        let base = w(x, y, 0.0);
        commands.spawn((
            Mesh3d(kit.cone.clone()),
            MeshMaterial3d(rock.clone()),
            Transform::from_translation(base + Vec3::Y * h / 2.0).with_scale(Vec3::new(
                r * SCALE,
                h,
                r * SCALE,
            )),
        ));
        commands.spawn((
            Mesh3d(kit.cone.clone()),
            MeshMaterial3d(snow.clone()),
            Transform::from_translation(base + Vec3::Y * (h * 0.86)).with_scale(Vec3::new(
                r * SCALE * 0.28,
                h * 0.3,
                r * SCALE * 0.28,
            )),
        ));
    }
    // the Danube and Lake Constance
    let water = glow(
        &mut m,
        Color::srgb(0.05, 0.12, 0.2),
        LinearRgba::rgb(0.02, 0.06, 0.13),
    );
    let danube: [(f32, f32); 9] = [
        (40.0, 24.0),
        (52.0, 25.0),
        (61.0, 25.5),
        (72.0, 28.0),
        (90.0, 27.6),
        (101.0, 30.5),
        (112.0, 33.0),
        (121.0, 40.0),
        (124.0, 55.0),
    ];
    for p in danube.windows(2) {
        let (a, b) = (p[0], p[1]);
        let len = (b.0 - a.0).hypot(b.1 - a.1) * SCALE;
        let ang = (b.1 - a.1).atan2(b.0 - a.0);
        commands.spawn((
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(water.clone()),
            Transform::from_translation(w(f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1), -0.05))
                .with_rotation(Quat::from_rotation_y(-ang))
                .with_scale(Vec3::new(len + 1.0, 0.1, 1.0)),
        ));
    }
    commands.spawn((
        Mesh3d(meshes.add(Circle::new(1.0))),
        MeshMaterial3d(water),
        Transform::from_translation(w(3.0, 37.5, -0.04))
            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
            .with_scale(Vec3::new(7.5 * SCALE, 4.5 * SCALE, 1.0)),
    ));
    // moon and moonlight
    commands.spawn((
        Mesh3d(kit.sphere.clone()),
        MeshMaterial3d(glow(
            &mut m,
            Color::srgb(0.9, 0.92, 1.0),
            LinearRgba::rgb(6.0, 6.0, 7.0),
        )),
        Transform::from_xyz(-180.0, 140.0, -260.0).with_scale(Vec3::splat(22.0)),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 700.0,
            color: Color::srgb(0.6, 0.7, 1.0),
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-80.0, 120.0, -120.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        MainCam,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 0.7,
            near: 0.5,
            far: 2000.0,
            ..default()
        }),
        Transform::from_xyz(0.0, 220.0, 170.0).looking_at(Vec3::ZERO, Vec3::Y),
        Bloom::NATURAL,
        DistanceFog {
            color: Color::srgb(0.01, 0.012, 0.03),
            directional_light_color: Color::NONE,
            directional_light_exponent: 30.0,
            falloff: FogFalloff::Linear {
                start: 260.0,
                end: 700.0,
            },
        },
    ));
}

/// Rebuild the network when the night or its loops change.
#[allow(clippy::too_many_lines)]
fn build_night(
    mut commands: Commands,
    kit: Res<Kit>,
    d: Res<Dispatch>,
    mut built: ResMut<Built>,
    old: Query<Entity, With<NightPart>>,
) {
    let key = (d.index, d.built.clone());
    if built.0.as_ref() == Some(&key) {
        return;
    }
    built.0 = Some(key);
    for e in &old {
        commands.entity(e).despawn();
    }
    let level = d.level();
    let net = &level.net;
    let part = |commands: &mut Commands, mat: &Handle<StandardMaterial>, t: Transform| {
        commands.spawn((
            NightPart,
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(mat.clone()),
            t,
        ));
    };
    for e in &net.edges {
        let (a, b) = (&net.nodes[e.a], &net.nodes[e.b]);
        let len = (b.x - a.x).hypot(b.y - a.y) * SCALE;
        let ang = (b.y - a.y).atan2(b.x - a.x);
        let mid = w(f32::midpoint(a.x, b.x), f32::midpoint(a.y, b.y), 0.15);
        let rot = Quat::from_rotation_y(-ang);
        let side = rot * Vec3::Z;
        let mat = match e.kind {
            Kind::Plain => &kit.rail,
            Kind::Snow => &kit.rail_snow,
            Kind::Ferry => &kit.ferry,
        };
        if e.kind == Kind::Ferry {
            part(
                &mut commands,
                mat,
                Transform::from_translation(mid)
                    .with_rotation(rot)
                    .with_scale(Vec3::new(len, 0.1, 2.4)),
            );
        } else if e.double {
            for s in [-0.55f32, 0.55] {
                part(
                    &mut commands,
                    mat,
                    Transform::from_translation(mid + side * s)
                        .with_rotation(rot)
                        .with_scale(Vec3::new(len + 0.3, 0.18, 0.32)),
                );
            }
        } else {
            part(
                &mut commands,
                mat,
                Transform::from_translation(mid)
                    .with_rotation(rot)
                    .with_scale(Vec3::new(len + 0.3, 0.18, 0.4)),
            );
        }
    }
    // stations: clusters of lights by size; line points: a lamp; sites: a ring
    for (n, node) in net.nodes.iter().enumerate() {
        let p = w(node.x, node.y, 0.0);
        if node.station {
            let k = u16::from(node.cap) * 5;
            for j in 0..k {
                let f = f32::from(j);
                let a = f * 2.399;
                let r = (f / f32::from(k)).sqrt() * (1.2 + f32::from(node.cap)) * 0.9;
                let h = 0.5 + ((f * 7.13).sin().abs()) * (0.6 + f32::from(node.cap) * 0.35);
                part(
                    &mut commands,
                    if j % 3 == 0 { &kit.city_dim } else { &kit.city },
                    Transform::from_translation(p + Vec3::new(a.cos() * r, h / 2.0, a.sin() * r))
                        .with_scale(Vec3::new(0.55, h, 0.55)),
                );
            }
            commands.spawn((
                NightPart,
                PointLight {
                    color: Color::srgb(1.0, 0.75, 0.4),
                    intensity: 250_000.0 * f32::from(node.cap),
                    range: 20.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_translation(p + Vec3::Y * 4.0),
            ));
        } else {
            commands.spawn((
                NightPart,
                Lamp(n),
                Mesh3d(kit.sphere.clone()),
                MeshMaterial3d(kit.green.clone()),
                Transform::from_translation(p + Vec3::Y * 0.9).with_scale(Vec3::splat(0.45)),
            ));
        }
        if level.sites.contains(&n) {
            commands.spawn((
                NightPart,
                SiteRing(n),
                Mesh3d(kit.ring.clone()),
                MeshMaterial3d(kit.site.clone()),
                Transform::from_translation(p + Vec3::Y * 0.2)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                    .with_scale(Vec3::splat(2.2)),
            ));
        }
        if d.built.contains(&n) {
            // the siding: a short parallel track beside the line, with a green lamp
            let along = net
                .edges
                .iter()
                .find(|e| e.a == n || e.b == n)
                .map_or(0.0, |e| {
                    let (a, b) = (&net.nodes[e.a], &net.nodes[e.b]);
                    (b.y - a.y).atan2(b.x - a.x)
                });
            let rot = Quat::from_rotation_y(-along);
            let side = rot * Vec3::Z;
            part(
                &mut commands,
                &kit.green,
                Transform::from_translation(p + side * 1.4 + Vec3::Y * 0.2)
                    .with_rotation(rot)
                    .with_scale(Vec3::new(5.0, 0.2, 0.3)),
            );
            for s in [-1.0f32, 1.0] {
                part(
                    &mut commands,
                    &kit.rail,
                    Transform::from_translation(
                        p + side * 0.7 + rot * Vec3::X * 2.9 * s + Vec3::Y * 0.18,
                    )
                    .with_rotation(rot * Quat::from_rotation_y(0.45 * s))
                    .with_scale(Vec3::new(1.8, 0.18, 0.3)),
                );
            }
        }
    }
    // trains: a string of cars each, hidden until they run
    for (t, svc) in level.services.iter().enumerate() {
        let (cars, body, windows) = match svc.class {
            Class::Express => (6u16, &kit.express, true),
            Class::Regio => (3, &kit.regio, true),
            Class::Freight => (8, &kit.freight, false),
        };
        commands
            .spawn((
                NightPart,
                TrainView(t),
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|p| {
                for c in 0..cars {
                    let x = -f32::from(c) * 1.55;
                    p.spawn((
                        Mesh3d(kit.cube.clone()),
                        MeshMaterial3d(body.clone()),
                        Transform::from_xyz(x, 0.55, 0.0).with_scale(Vec3::new(1.45, 0.75, 0.75)),
                    ));
                    if windows {
                        p.spawn((
                            Mesh3d(kit.cube.clone()),
                            MeshMaterial3d(kit.window.clone()),
                            Transform::from_xyz(x, 0.68, 0.0).with_scale(Vec3::new(1.2, 0.2, 0.8)),
                        ));
                    }
                }
                p.spawn((
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.head.clone()),
                    Transform::from_xyz(0.8, 0.5, 0.0).with_scale(Vec3::splat(0.38)),
                ));
                if svc.class == Class::Express {
                    p.spawn((
                        PointLight {
                            color: Color::srgb(1.0, 0.9, 0.7),
                            intensity: 60_000.0,
                            range: 9.0,
                            shadow_maps_enabled: false,
                            ..default()
                        },
                        Transform::from_xyz(2.0, 1.2, 0.0),
                    ));
                }
            });
    }
}

/// Rings: dim on free sites, bright under the cursor in planning.
fn sync_sites(
    kit: Res<Kit>,
    d: Res<Dispatch>,
    time: Res<Time>,
    mut q: Query<(
        &SiteRing,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let cur = d.order.get(d.cursor).copied();
    let planning = d.phase == Phase::Planning;
    let pulse = 1.0 + (time.elapsed_secs() * 4.0).sin() * 0.15;
    for (r, mut m, mut t, mut v) in &mut q {
        let on = planning && Some(r.0) == cur;
        m.0 = if on {
            kit.cursor.clone()
        } else {
            kit.site.clone()
        };
        t.scale = Vec3::splat(if on { 2.6 * pulse } else { 2.0 });
        *v = if planning || d.built.contains(&r.0) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// Trains where the sim has them, blended within the minute; late ones glow red.
fn sync_trains(
    kit: Res<Kit>,
    d: Res<Dispatch>,
    time: Res<Time>,
    mut q: Query<(&TrainView, &mut Transform, &mut Visibility, &Children)>,
    mut mats: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    let n = &d.night;
    let frac = if d.phase == Phase::Running {
        (d.frac / d.pace).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let blink = (time.elapsed_secs() * 3.0).sin() > 0.0;
    for (tv, mut t, mut v, kids) in &mut q {
        let Some((x, y, head)) = n.place(tv.0, frac) else {
            *v = Visibility::Hidden;
            continue;
        };
        *v = Visibility::Inherited;
        // standing trains sit a little to the side, on the platform road
        let standing = matches!(n.pos[tv.0], Pos::At { .. });
        let rot = Quat::from_rotation_y(-head);
        let side = if standing {
            rot * Vec3::Z * 0.9
        } else {
            Vec3::ZERO
        };
        t.translation = w(x, y, 0.2) + side;
        t.scale = Vec3::splat(1.6);
        t.rotation = rot;
        if tv.0 >= n.pos.len() {
            continue;
        }
        let late = n.minute > n.level.services[tv.0].sched.last().copied().unwrap_or(0)
            && !matches!(n.pos[tv.0], Pos::Arrived(_));
        if let Some(&first) = kids.first() {
            if let Ok(mut m) = mats.get_mut(first) {
                let svc = &n.level.services[tv.0];
                let body = match svc.class {
                    Class::Express => &kit.express,
                    Class::Regio => &kit.regio,
                    Class::Freight => &kit.freight,
                };
                m.0 = if late && blink {
                    kit.late.clone()
                } else {
                    body.clone()
                };
            }
        }
    }
}

/// Signal lamps: red while a train stands at or heads for the point.
fn sync_lamps(
    kit: Res<Kit>,
    d: Res<Dispatch>,
    mut q: Query<(&Lamp, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (l, mut m) in &mut q {
        if l.0 >= d.night.loops.len() {
            continue;
        }
        let busy = d.night.load(l.0) >= d.night.cap(l.0);
        m.0 = if busy {
            kit.red.clone()
        } else {
            kit.green.clone()
        };
    }
}

/// Frame the night's network, drifting slowly.
fn camera_rig(time: Res<Time>, d: Res<Dispatch>, mut cam: Query<&mut Transform, With<MainCam>>) {
    let net = &d.level().net;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for n in &net.nodes {
        x0 = x0.min(n.x);
        y0 = y0.min(n.y);
        x1 = x1.max(n.x);
        y1 = y1.max(n.y);
    }
    let centre = w(f32::midpoint(x0, x1), f32::midpoint(y0, y1), 0.0);
    let span = ((x1 - x0).max((y1 - y0) * 1.6) * SCALE).max(60.0);
    let sway = (time.elapsed_secs() * 0.05).sin() * span * 0.04;
    let eye = centre + Vec3::new(sway, span * 0.92, span * 0.36);
    let k = 1.0 - (-1.5 * time.delta_secs()).exp();
    for mut t in &mut cam {
        t.translation = t.translation.lerp(eye, k);
        let look = t.translation - (eye - centre);
        t.look_at(look, Vec3::Y);
    }
}

/// Planning: Left and Right pick a line point, Space builds or removes a loop, Enter
/// starts the night. Running: + and - change the pace.
fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    mut d: ResMut<Dispatch>,
    auto: Option<Res<NachtzugAutoplay>>,
) {
    if keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd) {
        d.pace = (d.pace * 0.5).max(0.01);
    }
    if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
        d.pace = (d.pace * 2.0).min(2.0);
    }
    if auto.is_some() {
        return;
    }
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyD) {
        d.step_cursor(1);
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyA) {
        d.step_cursor(-1);
    }
    if keys.just_pressed(KeyCode::Space) {
        d.toggle();
    }
    if keys.just_pressed(KeyCode::Enter) {
        d.start();
    }
}

/// Night, clock, loops and trains in the window title.
fn title(d: Res<Dispatch>, auto: Option<Res<NachtzugAutoplay>>, mut windows: Query<&mut Window>) {
    if !d.is_changed() {
        return;
    }
    let level = d.level();
    let n = &d.night;
    let running = n
        .pos
        .iter()
        .filter(|p| matches!(p, Pos::At { .. } | Pos::On { .. }))
        .count();
    let arrived = n
        .pos
        .iter()
        .filter(|p| matches!(p, Pos::Arrived(_)))
        .count();
    let phase = match d.phase {
        Phase::Planning => {
            let site = d
                .order
                .get(d.cursor)
                .map_or(String::new(), |&s| level.net.nodes[s].name.clone());
            format!(
                "planning: point {}/{} on {site} (Left/Right, Space build, Enter start)",
                d.cursor + 1,
                d.order.len()
            )
        }
        Phase::Running => format!("{running} running, {arrived} in"),
        Phase::Over(_) => match n.outcome {
            Outcome::Won => "every train on time".to_string(),
            Outcome::Late(t) => format!("{} late, plan again", level.services[t].name),
            _ => "trains blocked each other, plan again".to_string(),
        },
    };
    let text = format!(
        "Nachtzug | {} {}/4: {} | {} | loops {}/{} (par {}) | {} trains | {phase}{}{}",
        CHAPTERS[level.chapter],
        d.index % 4 + 1,
        level.name,
        clock(n.minute),
        d.built.len(),
        level.budget,
        d.par(),
        level.services.len(),
        if d.won {
            " | every night run on time"
        } else {
            ""
        },
        if auto.is_some() { " | autoplay" } else { "" }
    );
    for mut win in &mut windows {
        if win.title != text {
            win.title.clone_from(&text);
        }
    }
}

/// Click a ringed line point to build or remove a loop there.
#[allow(clippy::needless_pass_by_value)]
fn click(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<MainCam>>,
    mut d: ResMut<Dispatch>,
    auto: Option<Res<NachtzugAutoplay>>,
) {
    if auto.is_some() || d.phase != Phase::Planning || !buttons.just_pressed(MouseButton::Left) {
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
    let Some(dist) = ray.intersect_plane(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y)) else {
        return;
    };
    let p = ray.get_point(dist);
    let (x, y) = (p.x / SCALE + CENTRE.0, p.z / SCALE + CENTRE.1);
    let nodes = &d.level().net.nodes;
    let best = d
        .order
        .iter()
        .enumerate()
        .map(|(k, &n)| (k, (nodes[n].x - x).hypot(nodes[n].y - y)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((k, near)) = best {
        if near < 3.5 {
            d.cursor = k;
            d.toggle();
        }
    }
}

/// The on-screen panel: clock, loops, and every train's timetable and state.
#[allow(clippy::needless_pass_by_value, clippy::format_push_string)]
fn hud(d: Res<Dispatch>, auto: Option<Res<NachtzugAutoplay>>, hud: Option<ResMut<Hud>>) {
    let Some(mut hud) = hud else { return };
    if !d.is_changed() && !hud.is_added() {
        return;
    }
    let level = d.level();
    let n = &d.night;
    let mut status = format!(
        "{}   Loops {} of {} (par {})",
        clock(n.minute),
        d.built.len(),
        level.budget,
        d.par()
    );
    if d.phase == Phase::Planning {
        if let Some(&s) = d.order.get(d.cursor) {
            let built = if d.built.contains(&s) {
                "loop built"
            } else {
                "no loop"
            };
            status.push_str(&format!(
                "\nPoint {} of {} on {}: {built}",
                d.cursor + 1,
                d.order.len(),
                level.net.nodes[s].name
            ));
        }
    }
    for (t, svc) in level.services.iter().enumerate() {
        let state = match n.pos.get(t) {
            Some(Pos::Waiting) => format!("leaves {}", clock(svc.depart)),
            Some(Pos::Arrived(m)) => format!("in at {}", clock(*m)),
            Some(Pos::At { i, .. }) => format!("at {}", level.net.nodes[svc.path[*i]].name),
            Some(Pos::On { .. }) => "running".to_string(),
            None => String::new(),
        };
        let late = n.delay.get(t).copied().unwrap_or(0);
        status.push_str(&format!(
            "\n{}  due {}  {state}{}",
            svc.name,
            clock(svc.due()),
            if late > 0 && !matches!(n.pos.get(t), Some(Pos::Arrived(_))) {
                format!("  (held {late} min)")
            } else {
                String::new()
            }
        ));
    }
    let card = match d.phase {
        Phase::Planning if d.built.is_empty() && auto.is_none() => Some(format!(
            "{}: {}\nTrains meet head-on on single track. Build passing loops where they can wait,\nso every train gets in within its slack. You may build {}.",
            CHAPTERS[level.chapter],
            level.name,
            level.budget
        )),
        Phase::Over(t) if t < NIGHT_PAUSE => Some(match n.outcome {
            Outcome::Won if d.won => "Every train ran on time.\nAll twenty nights.".to_string(),
            Outcome::Won => format!("Every train on time.\n{} loops (par {})", d.built.len(), d.par()),
            Outcome::Late(t) => format!("{} is late.\nPlan again: your loops are kept.", level.services[t].name),
            _ => "Two trains blocked each other for good.\nPlan again: your loops are kept.".to_string(),
        }),
        _ => None,
    };
    let help = match (auto.is_some(), d.phase) {
        (true, _) => "Autoplay: the solver's loops, then the night   +/-: pace".to_string(),
        (false, Phase::Planning) => "Left/Right or stick: pick a point   Space/A or click a ring: build or remove a loop   Enter/Start: run the night".to_string(),
        _ => "+/- or RB/LB: faster or slower".to_string(),
    };
    let new = Hud {
        title: format!(
            "Nachtzug   {} {}/4: {}",
            CHAPTERS[level.chapter],
            d.index % 4 + 1,
            level.name
        ),
        status,
        help,
        card,
    };
    if *hud != new {
        *hud = new;
    }
}
