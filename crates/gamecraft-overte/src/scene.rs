//! Uhrwerk's floor as a place: the landings hang in an octagonal shaft, with a balcony
//! round the inside for visitors. The look follows the desktop game's `render_uhrwerk`.
//!
//! Everything is metres around the middle of the floor at landing height, +X east, +Y up.
//! What never moves is one model; each moving part is its own model with a pose per state,
//! and the visitor's client blends from one pose to the next.

use crate::glb::{build, Model, Paint, Piece, Shape};
use gamecraft_sim::clockwork::{Floor, Part, State, Style, Tile};
use glam::{Mat4, Quat, Vec3};
use serde_json::{json, Value};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

/// Metres per cell: wide enough to walk the landings yourself.
pub const CELL: f32 = 1.5;
/// Inner edge of the balcony, in cells from the middle.
const RING: f32 = 9.0;
/// Shaft wall, in cells from the middle.
const WALL: f32 = 11.4;
/// Middle of a standing avatar above its feet, metres: what Overte calls its position.
const EYES: f32 = 1.1;
/// Side of an octagon with inner radius 1.
const SIDE: f32 = 0.828_427;

/// A position and a rotation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Metres.
    pub at: Vec3,
    /// Rotation.
    pub turn: Quat,
}

impl Pose {
    fn at(at: Vec3) -> Self {
        Self {
            at,
            turn: Quat::IDENTITY,
        }
    }

    /// `[x, y, z, qx, qy, qz, qw]`.
    #[must_use]
    #[allow(clippy::many_single_char_names)]
    pub fn json(self) -> Value {
        let [x, y, z] = self.at.to_array();
        let [a, b, c, d] = self.turn.to_array();
        json!([x, y, z, a, b, c, d])
    }
}

/// What makes an item move.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drive {
    /// Nothing.
    Fixed,
    /// Turns for ever, radians per second about its own axis.
    Spin(Vec3),
    /// Cell `1` of gate `0`.
    Gate(usize, usize),
    /// Pendulum of gate `0`.
    Pendulum(usize),
    /// Turntable of gate `0`.
    Turntable(usize),
    /// Platform of wheel `0`.
    Platform(usize),
    /// The apprentice.
    Apprentice,
}

/// One thing in the world.
#[derive(Debug, Clone, PartialEq)]
struct Item {
    model: &'static str,
    pose: Pose,
    drive: Drive,
    /// Overte collision shape, `none` to pass through.
    solid: &'static str,
    /// Name sent back when a visitor presses it.
    button: Option<&'static str>,
    /// Is it a real entity of the world ([`Scene::world`]) instead of the client's own?
    placed: bool,
}

/// A floor, ready to be shown.
#[derive(Debug, Clone)]
pub struct Scene {
    /// Model files by name.
    pub models: Vec<(&'static str, Model)>,
    items: Vec<Item>,
    lights: Vec<(Vec3, f32)>,
}

fn f(v: i32) -> f32 {
    f32::from(i16::try_from(v).unwrap_or(0))
}

/// Middle of a cell.
fn cell(fl: &Floor, x: i32, y: i32, lift: f32) -> Vec3 {
    Vec3::new(f(x) - f(fl.w - 1) / 2.0, lift, f(y) - f(fl.h - 1) / 2.0) * CELL
}

/// A piece given in cells, built in metres.
fn piece(shape: Shape, paint: Paint, at: Vec3, turn: Quat, size: Vec3) -> Piece {
    Piece {
        shape,
        paint,
        place: Mat4::from_scale(Vec3::splat(CELL))
            * Mat4::from_scale_rotation_translation(size, turn, at),
    }
}

fn block(paint: Paint, at: Vec3, size: Vec3) -> Piece {
    piece(Shape::Cube, paint, at, Quat::IDENTITY, size)
}

/// A gear lying flat, axis +Y.
fn gear(radius: f32, teeth: u16) -> Vec<Piece> {
    let disc = |paint, wide: f32, high: f32| {
        piece(
            Shape::Cylinder,
            paint,
            Vec3::ZERO,
            Quat::IDENTITY,
            Vec3::new(wide, high, wide),
        )
    };
    let mut out = vec![
        disc(Paint::Gold, radius * 2.0, 0.28),
        disc(Paint::Iron, radius * 1.6, 0.3),
        disc(Paint::Brass, radius * 0.45, 0.5),
    ];
    let mut bars = |n: u16, r: f32, paint, size: Vec3| {
        for k in 0..n {
            let a = f32::from(k) / f32::from(n) * TAU;
            let at = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
            out.push(piece(
                Shape::Cube,
                paint,
                at,
                Quat::from_rotation_y(-a),
                size,
            ));
        }
    };
    bars(
        teeth,
        radius + 0.12,
        Paint::Gold,
        Vec3::new(0.3, 0.26, 0.22),
    );
    let spoke = Vec3::new(radius * 0.8, 0.36, 0.14);
    bars(6, radius * 0.45, Paint::Brass, spoke);
    out
}

fn landings(fl: &Floor) -> (Vec<Piece>, Vec<Vec3>) {
    let mut out = Vec::new();
    let mut lights = Vec::new();
    let mut lamps = 0;
    for y in 0..fl.h {
        for x in 0..fl.w {
            let tile = fl.tile(x, y);
            if tile == Tile::Void {
                continue;
            }
            let c = cell(fl, x, y, 0.0) / CELL;
            let paint = if (x + y) % 2 == 0 {
                Paint::Stone
            } else {
                Paint::Dark
            };
            out.push(block(paint, c - Vec3::Y * 0.2, Vec3::new(0.98, 0.4, 0.98)));
            // a corbel, so the landing reads as built out over the shaft
            out.push(block(
                Paint::Dark,
                c - Vec3::Y * 0.8,
                Vec3::new(0.7, 0.8, 0.7),
            ));
            if tile == Tile::Exit {
                for k in 0..9u16 {
                    let a = f32::from(k) * 0.7;
                    out.push(piece(
                        Shape::Cube,
                        Paint::Gold,
                        c + Vec3::new(a.cos() * 0.25, 0.1 + f32::from(k) * 0.32, a.sin() * 0.25),
                        Quat::from_rotation_y(-a),
                        Vec3::new(0.7, 0.08, 0.26),
                    ));
                }
                let lamp = c + Vec3::Y * 3.2;
                out.push(piece(
                    Shape::Sphere,
                    Paint::Glow,
                    lamp,
                    Quat::IDENTITY,
                    Vec3::splat(0.35),
                ));
                lights.push(lamp * CELL);
            }
            if tile == Tile::Start || (tile == Tile::Stone && lamps < 4 && (x + 2 * y) % 7 == 0) {
                lamps += 1;
                let foot = c + Vec3::new(-0.38, 0.0, -0.38);
                out.push(block(
                    Paint::Iron,
                    foot + Vec3::Y * 0.55,
                    Vec3::new(0.05, 1.1, 0.05),
                ));
                let lamp = foot + Vec3::Y * 1.15;
                out.push(piece(
                    Shape::Sphere,
                    Paint::Glow,
                    lamp,
                    Quat::IDENTITY,
                    Vec3::splat(0.16),
                ));
                lights.push(lamp * CELL);
            }
        }
    }
    (out, lights)
}

/// Walls, windows and the visitors' balcony with its gangway to the first landing.
fn shaft(fl: &Floor) -> Vec<Piece> {
    let mut out = Vec::new();
    for side in 0..8u16 {
        let a = f32::from(side) * FRAC_PI_4;
        let turn = Quat::from_rotation_y(-a);
        let out_to = |r: f32, up: f32| Vec3::new(a.cos() * r, up, a.sin() * r);
        let wall =
            |paint, r: f32, up: f32, size| piece(Shape::Cube, paint, out_to(r, up), turn, size);
        out.push(wall(
            Paint::Wall,
            WALL + 0.3,
            1.0,
            Vec3::new(0.6, 30.0, (WALL + 0.6) * SIDE + 0.1),
        ));
        for band in [-6.0, 4.6, 13.0] {
            out.push(wall(
                Paint::Dark,
                WALL - 0.05,
                band,
                Vec3::new(0.3, 0.35, WALL * SIDE),
            ));
        }
        let middle = f32::midpoint(RING, WALL);
        out.push(wall(
            Paint::Stone,
            middle,
            -0.2,
            Vec3::new(WALL - RING, 0.4, WALL * SIDE),
        ));
        if side % 2 == 1 {
            for up in [2.9, 9.0] {
                out.push(wall(
                    Paint::Moon,
                    WALL - 0.02,
                    up,
                    Vec3::new(0.06, 3.0, 0.8),
                ));
            }
        }
        // the rail leaves a gap on the west side for the gangway
        let long = RING * SIDE;
        let spans: &[(f32, f32)] = if side == 4 {
            &[(-0.29, 0.42), (0.29, 0.42)]
        } else {
            &[(0.0, 1.0)]
        };
        for &(mid, share) in spans {
            let along = Vec3::new(-a.sin(), 0.0, a.cos()) * mid * long;
            for up in [0.38, 0.7] {
                out.push(piece(
                    Shape::Cube,
                    Paint::Brass,
                    out_to(RING + 0.1, up) + along,
                    turn,
                    Vec3::new(0.05, 0.05, long * share),
                ));
            }
        }
        for post in 0..5u16 {
            let t = (f32::from(post) / 4.0 - 0.5) * 0.98;
            if side == 4 && t.abs() < 0.05 {
                continue;
            }
            let along = Vec3::new(-a.sin(), 0.0, a.cos()) * t * long;
            out.push(piece(
                Shape::Cube,
                Paint::Iron,
                out_to(RING + 0.1, 0.35) + along,
                turn,
                Vec3::new(0.07, 0.72, 0.07),
            ));
        }
    }
    let start = fl.start();
    let c = cell(fl, start.0, start.1, 0.0) / CELL;
    let (west, east) = (-RING - 0.1, c.x - 0.5);
    out.push(block(
        Paint::Dark,
        Vec3::new(f32::midpoint(west, east), -0.12, c.z),
        Vec3::new(east - west, 0.2, 0.7),
    ));
    out
}

fn apprentice() -> Vec<Piece> {
    let p = |shape, paint, at: [f32; 3], size: [f32; 3]| {
        piece(shape, paint, at.into(), Quat::IDENTITY, size.into())
    };
    vec![
        p(
            Shape::Cylinder,
            Paint::Brass,
            [0.0, 0.38, 0.0],
            [0.36, 0.5, 0.36],
        ),
        p(
            Shape::Cylinder,
            Paint::Iron,
            [0.0, 0.07, 0.0],
            [0.42, 0.14, 0.42],
        ),
        p(Shape::Sphere, Paint::Gold, [0.0, 0.8, 0.0], [0.32; 3]),
        p(Shape::Sphere, Paint::Glow, [0.08, 0.84, 0.14], [0.06; 3]),
        p(Shape::Sphere, Paint::Glow, [-0.08, 0.84, 0.14], [0.06; 3]),
        p(
            Shape::Cube,
            Paint::Gold,
            [0.0, 0.45, -0.25],
            [0.05, 0.05, 0.2],
        ),
        p(
            Shape::Cube,
            Paint::Gold,
            [0.0, 0.45, -0.36],
            [0.3, 0.12, 0.04],
        ),
    ]
}

fn moving_models() -> Vec<(&'static str, Vec<Piece>)> {
    vec![
        (
            "bridge",
            vec![
                block(Paint::Brass, Vec3::ZERO, Vec3::new(0.94, 0.14, 0.9)),
                block(Paint::Iron, Vec3::Z * 0.42, Vec3::new(0.96, 0.18, 0.05)),
                block(Paint::Iron, Vec3::Z * -0.42, Vec3::new(0.96, 0.18, 0.05)),
            ],
        ),
        (
            "platform",
            vec![block(Paint::Brass, Vec3::ZERO, Vec3::new(0.92, 0.16, 0.92))],
        ),
        (
            "plank",
            vec![block(Paint::Brass, Vec3::ZERO, Vec3::new(2.96, 0.14, 0.9))],
        ),
        (
            "pendulum",
            vec![
                block(Paint::Brass, Vec3::Y * -2.0, Vec3::new(0.06, 4.0, 0.06)),
                piece(
                    Shape::Cylinder,
                    Paint::Gold,
                    Vec3::Y * -4.1,
                    Quat::from_rotation_z(FRAC_PI_2),
                    Vec3::new(0.9, 0.22, 0.9),
                ),
            ],
        ),
        ("apprentice", apprentice()),
        (
            "button",
            vec![
                piece(
                    Shape::Cylinder,
                    Paint::Iron,
                    Vec3::Y * -0.3,
                    Quat::IDENTITY,
                    Vec3::new(0.1, 0.6, 0.1),
                ),
                piece(
                    Shape::Cylinder,
                    Paint::Brass,
                    Vec3::ZERO,
                    Quat::IDENTITY,
                    Vec3::new(0.3, 0.06, 0.3),
                ),
                piece(
                    Shape::Sphere,
                    Paint::Glow,
                    Vec3::Y * 0.04,
                    Quat::IDENTITY,
                    Vec3::new(0.18, 0.1, 0.18),
                ),
            ],
        ),
        ("gear-a", gear(3.4, 26)),
        ("gear-b", gear(2.3, 16)),
        ("gear-c", gear(4.4, 32)),
        ("gear-wall", gear(2.2, 20)),
        ("hub", gear(0.6, 10)),
    ]
}

/// Buttons on the west balcony: name, place in cells, label.
const BUTTONS: [(&str, f32, &str); 3] = [
    ("clock", -1.5, "Clock"),
    ("back", -2.2, "Wind back"),
    ("restart", -2.9, "Restart"),
];

impl Scene {
    /// Build the world of a floor.
    #[must_use]
    ///
    /// Overte collides avatars with real entities only, not with a client's local ones, so
    /// what visitors stand on is `placed`: always the shaft, and the landings too unless the
    /// game `climbs` to floors with other landings.
    pub fn new(fl: &Floor, climbs: bool) -> Self {
        let (mut fixed, lights) = landings(fl);
        let mut items = Vec::new();
        for (mi, mech) in fl.mechs.iter().enumerate() {
            Self::mechanism(fl, mi, &mech.part, mech.style, &mut fixed, &mut items);
        }
        let start = fl.start();
        items.push(Item {
            model: "apprentice",
            pose: Pose::at(cell(fl, start.0, start.1, 0.0)),
            drive: Drive::Apprentice,
            solid: "none",
            button: None,
            placed: false,
        });
        for (model, at, speed) in [
            ("gear-a", Vec3::new(-3.4, -3.4, 1.2), 0.12),
            ("gear-b", Vec3::new(3.6, -4.8, -1.6), -0.19),
            ("gear-c", Vec3::new(0.0, -7.0, 0.0), 0.07),
        ] {
            items.push(Item {
                model,
                pose: Pose::at(at * CELL),
                drive: Drive::Spin(Vec3::Y * speed),
                solid: "none",
                button: None,
                placed: false,
            });
        }
        // two gears of the striking train on the north wall, facing the shaft
        for (x, speed) in [(-2.3, 0.2), (2.4, -0.2)] {
            items.push(Item {
                model: "gear-wall",
                pose: Pose {
                    at: Vec3::new(x, 7.6, -(WALL - 0.6)) * CELL,
                    turn: Quat::from_rotation_x(FRAC_PI_2),
                },
                drive: Drive::Spin(Vec3::Z * speed),
                solid: "none",
                button: None,
                placed: false,
            });
        }
        for (name, z, _) in BUTTONS {
            items.push(Item {
                model: "button",
                pose: Pose::at(Vec3::new(-RING - 0.45, 0.6, z) * CELL),
                drive: Drive::Fixed,
                // Overte's mouse only hits what is solid
                solid: "box",
                button: Some(name),
                placed: false,
            });
        }
        for model in ["floor", "shaft"] {
            items.push(Item {
                model,
                pose: Pose::at(Vec3::ZERO),
                drive: Drive::Fixed,
                solid: "static-mesh",
                button: None,
                placed: model == "shaft" || !climbs,
            });
        }
        let mut parts = moving_models();
        parts.push(("floor", fixed));
        parts.push(("shaft", shaft(fl)));
        let models = parts
            .into_iter()
            .filter(|(name, _)| items.iter().any(|i| i.model == *name))
            .filter_map(|(name, pieces)| Some((name, build(name, &pieces)?)))
            .collect();
        Self {
            models,
            items,
            lights: lights
                .into_iter()
                .enumerate()
                .map(|(i, at)| (at, if i == 0 { 9.0 } else { 7.0 }))
                .collect(),
        }
    }

    fn mechanism(
        fl: &Floor,
        mi: usize,
        part: &Part,
        style: Style,
        fixed: &mut Vec<Piece>,
        items: &mut Vec<Item>,
    ) {
        let mut add = |model, at: Vec3, drive, solid| {
            items.push(Item {
                model,
                pose: Pose::at(at),
                drive,
                solid,
                button: None,
                placed: false,
            });
        };
        match (part, style) {
            (Part::Gate { cells, .. }, Style::Turntable) => {
                let c = cells.first().copied().unwrap_or((0, 0));
                let at = cell(fl, c.0, c.1, -0.05);
                fixed.push(piece(
                    Shape::Cylinder,
                    Paint::Iron,
                    at / CELL - Vec3::Y * 0.12,
                    Quat::IDENTITY,
                    Vec3::new(1.4, 0.12, 1.4),
                ));
                add("plank", at, Drive::Turntable(mi), "box");
            }
            (Part::Gate { cells, .. }, Style::Pendulum) => {
                for &(x, y) in cells {
                    let pivot = cell(fl, x, y, 4.6);
                    // a beam across the shaft, for the pivot to hang from
                    fixed.push(block(
                        Paint::Iron,
                        pivot / CELL * Vec3::new(1.0, 1.0, 0.0) + Vec3::Y * 0.1,
                        Vec3::new(0.25, 0.25, WALL * 2.0),
                    ));
                    add("pendulum", pivot, Drive::Pendulum(mi), "none");
                }
            }
            (Part::Gate { cells, .. }, _) => {
                for (ci, &(x, y)) in cells.iter().enumerate() {
                    add("bridge", cell(fl, x, y, -0.07), Drive::Gate(mi, ci), "box");
                }
            }
            (Part::Wheel { path }, _) => {
                let mut sum = Vec3::ZERO;
                for &(x, y) in path {
                    let at = cell(fl, x, y, -0.3);
                    sum += at;
                    fixed.push(block(Paint::Iron, at / CELL, Vec3::new(0.5, 0.1, 0.5)));
                }
                let n = f32::from(u16::try_from(path.len().max(1)).unwrap_or(1));
                let hub = sum / n - Vec3::Y * 0.3 * CELL;
                add("hub", hub, Drive::Spin(Vec3::Y * 0.6), "none");
                add("platform", Vec3::ZERO, Drive::Platform(mi), "box");
            }
        }
    }

    /// Where every item is in a state, in item order; `None` for what no state moves.
    /// `facing` is the way the apprentice looks.
    #[must_use]
    pub fn poses(&self, fl: &Floor, s: &State, facing: Quat) -> Vec<Option<Pose>> {
        let open = |m: usize, c: usize| match fl.mechs.get(m).map(|k| &k.part) {
            Some(Part::Gate { open, .. }) => {
                open.get(c).copied().unwrap_or(0) & (1 << s.phase[m]) != 0
            }
            _ => false,
        };
        self.items
            .iter()
            .map(|item| match item.drive {
                Drive::Fixed | Drive::Spin(_) => None,
                Drive::Gate(m, c) if open(m, c) => Some(item.pose),
                Drive::Gate(..) => Some(Pose {
                    at: item.pose.at - Vec3::Y * 1.3 * CELL,
                    turn: Quat::from_rotation_z(1.15),
                }),
                Drive::Pendulum(m) => {
                    let side = if s.phase[m].is_multiple_of(2) {
                        0.95
                    } else {
                        -0.95
                    };
                    let swing = if open(m, 0) { side } else { 0.0 };
                    Some(Pose {
                        at: item.pose.at,
                        turn: Quat::from_rotation_z(swing),
                    })
                }
                Drive::Turntable(m) => Some(Pose {
                    at: item.pose.at,
                    turn: Quat::from_rotation_y(if open(m, 1) { 0.0 } else { FRAC_PI_2 }),
                }),
                Drive::Platform(m) => {
                    let (x, y) = fl.platform(m, s).unwrap_or((0, 0));
                    Some(Pose::at(cell(fl, x, y, -0.05)))
                }
                Drive::Apprentice => Some(Pose {
                    at: cell(fl, s.x, s.y, 0.0),
                    turn: facing,
                }),
            })
            .collect()
    }

    /// The scene file for the world itself: the entity with the script, and what is solid.
    /// `XRCraft` imports it into a domain; Overte also opens it directly, without a domain.
    /// `host` is where this server is reached.
    #[must_use]
    pub fn world(&self, host: &str) -> Value {
        let id = |n: usize| format!("{{6a3e0c1e-0000-4000-8000-{n:012x}}}");
        let xyz = |v: Vec3| json!({ "x": v.x, "y": v.y, "z": v.z });
        let mut entities = vec![json!({
            "id": id(1), "type": "Box", "name": "GameCraft Uhrwerk",
            "position": xyz(Vec3::ZERO), "dimensions": xyz(Vec3::splat(0.1)),
            "visible": false, "collisionless": true, "lifetime": -1,
            "grab": { "grabbable": false },
            "script": format!("http://{host}/world.js"),
        })];
        for item in self.items.iter().filter(|i| i.placed) {
            let Some((name, model)) = self.models.iter().find(|(n, _)| *n == item.model) else {
                continue;
            };
            entities.push(json!({
                "id": id(entities.len() + 1), "type": "Model",
                "name": format!("gamecraft-world {name}"),
                "modelURL": format!("http://{host}/model/{}", file_name(name, model)),
                "position": xyz(item.pose.at + model.centre), "dimensions": xyz(model.size),
                "shapeType": item.solid, "lifetime": -1, "grab": { "grabbable": false },
            }));
        }
        let a = Self::arrival();
        // facing east, over the gangway
        let path = format!("/{:.2},{:.2},{:.2}/0,-0.7071,0,0.7071", a.x, a.y, a.z);
        json!({ "DataVersion": 1, "Id": id(0), "Version": 133,
                "Paths": { "/": path }, "Entities": entities })
    }

    /// Where a visitor should arrive: on the west balcony, by the buttons.
    #[must_use]
    pub fn arrival() -> Vec3 {
        Vec3::new(-RING - 1.4, 0.0, -0.6) * CELL + Vec3::Y * EYES
    }

    /// The scene message for a client. Model addresses are `/model/<name>-<hash>.glb`.
    #[must_use]
    pub fn json(&self, fl: &Floor) -> Value {
        let models: serde_json::Map<String, Value> = self
            .models
            .iter()
            .map(|(name, m)| {
                (
                    (*name).to_string(),
                    json!({ "file": file_name(name, m), "size": m.size.to_array(),
                            "centre": m.centre.to_array() }),
                )
            })
            .collect();
        let items: Vec<Value> = self
            .items
            .iter()
            .map(|i| {
                json!({
                    "model": i.model,
                    "pose": i.pose.json(),
                    "solid": i.solid,
                    "spin": if let Drive::Spin(s) = i.drive { json!(s.to_array()) } else { Value::Null },
                    "button": i.button,
                    "placed": i.placed,
                })
            })
            .collect();
        let labels: Vec<Value> = BUTTONS
            .iter()
            .map(|(_, z, text)| {
                json!({ "text": text, "at": (Vec3::new(-RING - 0.3, 0.86, *z) * CELL).to_array(),
                        "size": [0.95, 0.22], "line": 0.13 })
            })
            .collect();
        json!({
            "type": "scene",
            "cell": CELL,
            "grid": [fl.w, fl.h],
            "models": models,
            "items": items,
            "labels": labels,
            "panel": { "at": (Vec3::new(-RING + 0.15, 1.75, -2.2) * CELL).to_array(),
                       "size": [3.0, 1.15], "line": 0.15 },
            "lights": self.lights.iter().map(|(at, r)| json!({ "at": at.to_array(), "radius": r })).collect::<Vec<_>>(),
            "arrival": Self::arrival().to_array(),
            "falls_below": -4.0,
            "radius": WALL * CELL,
        })
    }
}

/// File name of a model: the content hash keeps Overte's cache from serving an old one.
#[must_use]
pub fn file_name(name: &str, model: &Model) -> String {
    let hash = model.bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{name}-{:08x}.glb", hash >> 32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamecraft_sim::clockwork::floors;

    #[test]
    fn every_item_has_a_model_and_moving_ones_have_poses() {
        for fl in floors() {
            let scene = Scene::new(&fl, false);
            let poses = scene.poses(&fl, &fl.initial(), Quat::IDENTITY);
            assert_eq!(poses.len(), scene.items.len());
            for (item, pose) in scene.items.iter().zip(&poses) {
                assert!(
                    scene.models.iter().any(|(n, _)| *n == item.model),
                    "{} has no model",
                    item.model
                );
                let still = matches!(item.drive, Drive::Fixed | Drive::Spin(_));
                assert_eq!(pose.is_none(), still, "{}", item.model);
            }
        }
    }

    #[test]
    fn an_open_bridge_lies_across_and_a_closed_one_hangs() {
        for fl in floors() {
            let scene = Scene::new(&fl, true);
            let s = fl.initial();
            for (item, pose) in scene.items.iter().zip(scene.poses(&fl, &s, Quat::IDENTITY)) {
                if let (Drive::Gate(m, c), Some(pose)) = (item.drive, pose) {
                    if let Part::Gate { cells, .. } = &fl.mechs[m].part {
                        let (x, y) = cells[c];
                        let level = (pose.at.y - item.pose.at.y).abs() < 1e-4;
                        if level {
                            assert!((pose.at - cell(&fl, x, y, -0.07)).length() < 1e-4);
                        }
                        assert_eq!(level, pose.turn == Quat::IDENTITY);
                    }
                }
            }
        }
    }

    #[test]
    fn what_carries_a_visitor_is_in_the_world_file() {
        let Some(fl) = floors().into_iter().next() else {
            unreachable!("no floors");
        };
        let names = |climbs| -> Vec<String> {
            Scene::new(&fl, climbs).world("h:1")["Entities"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e["name"].as_str().map(str::to_string))
                .collect()
        };
        assert_eq!(
            names(false),
            [
                "GameCraft Uhrwerk",
                "gamecraft-world floor",
                "gamecraft-world shaft"
            ]
        );
        assert_eq!(names(true), ["GameCraft Uhrwerk", "gamecraft-world shaft"]);
    }

    #[test]
    fn the_landings_stay_inside_the_balcony() {
        for fl in floors().iter().take_while(|f| f.clutches == 0) {
            let corner = Vec3::new(f(fl.w), 0.0, f(fl.h)) / 2.0;
            assert!(corner.length() < RING, "{}", fl.name);
        }
    }
}
