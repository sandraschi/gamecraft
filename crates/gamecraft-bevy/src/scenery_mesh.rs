//! Scenery geometry for the toy railway: trees, houses and a stone arch bridge as plain
//! vertex data. No renderer here, so the shapes are tested headless; `scenery.rs` turns
//! them into Bevy meshes.
//!
//! Everything is a triangle list with per-vertex colour, so one tree is one mesh and one
//! draw, and a forest is a handful of meshes drawn many times. Shapes depend only on
//! their parameters and a seed.
//!
//! The house and the bridge grew out of a crate written by deepseek-flash in a local
//! benchmark (2026-12-26); the trees replace its blobs.

// Geometry reads best with the letters geometry uses: r, y, n for right, up, out.
#![allow(clippy::many_single_char_names, clippy::similar_names)]

use bevy::math::Vec3;
use std::f32::consts::{PI, TAU};

/// Deterministic scatter.
#[derive(Debug, Clone)]
pub struct Lcg(pub u32);

impl Lcg {
    /// Next value in [0, 1).
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f32::from(u16::try_from(self.0 >> 16).unwrap_or(0)) / 65_536.0
    }

    /// Next index below `n`.
    pub fn pick(&mut self, n: usize) -> usize {
        self.unit();
        usize::try_from(self.0 >> 16).unwrap_or(0) % n.max(1)
    }

    /// Next value in [a, b).
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }

    /// Heads or tails.
    pub fn next_bool(&mut self) -> bool {
        self.unit() < 0.5
    }
}

/// Small integers to float without an `as` cast.
#[must_use]
pub fn fi(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// A triangle mesh: positions in metres, unit normals, linear RGBA vertex colours.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshData {
    /// Vertex positions.
    pub positions: Vec<[f32; 3]>,
    /// Unit normals, one per vertex.
    pub normals: Vec<[f32; 3]>,
    /// Linear RGBA, one per vertex.
    pub colors: Vec<[f32; 4]>,
    /// Three per triangle, counter-clockwise seen from outside.
    pub indices: Vec<u32>,
}

fn to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

impl MeshData {
    /// Number of triangles.
    #[must_use]
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Lowest and highest corner of the bounding box.
    #[must_use]
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.positions.iter().map(|p| Vec3::from_array(*p)).fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        )
    }

    /// One triangle with its own normal and colour (sRGB) per corner. A normal that
    /// would point behind the face is bent back to the front, so foliage can be shaded
    /// softly without ever lighting the wrong side. Slivers are dropped.
    pub fn tri_soft(&mut self, p: [Vec3; 3], n: [Vec3; 3], c: [Vec3; 3]) {
        let face = (p[1] - p[0]).cross(p[2] - p[0]);
        if face.length_squared() < 1e-10 {
            return;
        }
        let face = face.normalize();
        for k in 0..3 {
            let mut normal = n[k].normalize_or_zero();
            let facing = normal.dot(face);
            if facing < 0.2 {
                normal = (normal + face * (0.45 - facing)).normalize_or_zero();
            }
            if normal.dot(face) < 0.05 {
                normal = face;
            }
            self.indices
                .push(u32::try_from(self.positions.len()).unwrap_or(u32::MAX));
            self.positions.push(p[k].to_array());
            self.normals.push(normal.to_array());
            self.colors
                .push([to_linear(c[k].x), to_linear(c[k].y), to_linear(c[k].z), 1.0]);
        }
    }

    /// One flat triangle in one colour.
    pub fn tri(&mut self, p: [Vec3; 3], color: Vec3) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        self.tri_soft(p, [n; 3], [color; 3]);
    }

    /// One flat quad in one colour, corners counter-clockwise from outside.
    pub fn quad(&mut self, p: [Vec3; 4], color: Vec3) {
        self.tri([p[0], p[1], p[2]], color);
        self.tri([p[0], p[2], p[3]], color);
    }

    /// One flat quad turned so that it faces `out`.
    pub fn quad_facing(&mut self, p: [Vec3; 4], out: Vec3, color: Vec3) {
        if (p[2] - p[0]).cross(p[3] - p[1]).dot(out) < 0.0 {
            self.quad([p[3], p[2], p[1], p[0]], color);
        } else {
            self.quad(p, color);
        }
    }

    /// A closed six-sided solid from two matching quads (say bottom and top).
    pub fn hexa(&mut self, a: [Vec3; 4], b: [Vec3; 4], color: Vec3) {
        let center = (a.iter().sum::<Vec3>() + b.iter().sum::<Vec3>()) / 8.0;
        let mut face = |q: [Vec3; 4]| {
            let mid = q.iter().sum::<Vec3>() / 4.0;
            self.quad_facing(q, mid - center, color);
        };
        face(a);
        face(b);
        for k in 0..4 {
            let j = (k + 1) % 4;
            face([a[k], a[j], b[j], b[k]]);
        }
    }

    /// A tapered tube along `path` (centre, radius, colour); open at both ends unless the
    /// last radius is tiny.
    fn tube(&mut self, path: &[(Vec3, f32, Vec3)], sides: usize) {
        // One frame carried along the whole tube, so the rings of neighbouring pieces meet.
        let first = match path {
            [a, b, ..] => (b.0 - a.0).normalize_or_zero(),
            _ => return,
        };
        let right = first.any_orthonormal_vector();
        let fore = first.cross(right);
        for pair in path.windows(2) {
            let ((p0, r0, c0), (p1, r1, c1)) = (pair[0], pair[1]);
            let spoke = |i: usize| {
                let a = TAU * fi(i % sides) / fi(sides);
                right * a.cos() + fore * a.sin()
            };
            for i in 0..sides {
                let (d0, d1) = (spoke(i), spoke(i + 1));
                let (a, b) = (p0 + d0 * r0, p0 + d1 * r0);
                let (c, d) = (p1 + d1 * r1, p1 + d0 * r1);
                self.tri_soft([a, b, c], [d0, d1, d1], [c0, c0, c1]);
                self.tri_soft([a, c, d], [d0, d1, d0], [c0, c1, c1]);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------------------------

/// What grows on the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Species {
    /// Tall, dark, drooping branch tiers.
    Spruce,
    /// Broad clustered crown: beech, oak, linden.
    Broadleaf,
    /// White trunk, light and airy crown.
    Birch,
    /// Undergrowth: hazel, elder, a garden shrub.
    Bush,
}

impl Species {
    /// Every species.
    pub const ALL: [Self; 4] = [Self::Spruce, Self::Broadleaf, Self::Birch, Self::Bush];

    /// How many different meshes of this species stand on the table.
    #[must_use]
    pub fn variants(self) -> usize {
        match self {
            Self::Spruce | Self::Broadleaf => 6,
            Self::Birch => 4,
            Self::Bush => 3,
        }
    }

    /// Triangle budget of one tree.
    #[must_use]
    pub fn budget(self) -> usize {
        match self {
            Self::Spruce => 1000,
            Self::Broadleaf => 1800,
            Self::Birch => 1900,
            Self::Bush => 420,
        }
    }

    /// Widest crown radius of any variant at scale 1, metres.
    #[must_use]
    pub fn reach(self) -> f32 {
        match self {
            Self::Spruce => 3.1,
            Self::Broadleaf => 4.9,
            Self::Birch => 3.0,
            Self::Bush => 1.7,
        }
    }
}

/// One tree, standing at the origin, its trunk reaching a little into the ground.
#[must_use]
pub fn tree(species: Species, seed: u32) -> MeshData {
    let mut rng = Lcg(seed.wrapping_mul(7919).wrapping_add(101));
    for _ in 0..3 {
        rng.unit();
    }
    match species {
        Species::Spruce => spruce(&mut rng),
        Species::Broadleaf => broadleaf(&mut rng),
        Species::Birch => birch(&mut rng),
        Species::Bush => bush(&mut rng),
    }
}

/// Whorls of drooping fronds. Each frond is a shallow roof: a lit ridge, two falling
/// flanks, a dark underside, so the tiers cast shade on each other even without shadows.
fn spruce(rng: &mut Lcg) -> MeshData {
    let mut out = MeshData::default();
    let height = rng.range(9.0, 13.5);
    let reach = height * rng.range(0.17, 0.215);
    let clear = height * rng.range(0.05, 0.13);
    let bark = Vec3::new(0.27, 0.19, 0.14);
    out.tube(
        &[
            (Vec3::new(0.0, -0.4, 0.0), 0.30, bark * 0.8),
            (Vec3::new(0.0, height * 0.3, 0.0), 0.19, bark),
            (Vec3::new(0.0, height * 0.9, 0.0), 0.04, bark),
        ],
        6,
    );
    let (deep, mid, tip) = (
        Vec3::new(0.055, 0.115, 0.075),
        Vec3::new(0.115, 0.225, 0.125),
        Vec3::new(0.235, 0.375, 0.185),
    );
    let tiers = 18 + rng.pick(3);
    let mut turn = 0.0_f32;
    for t in 0..tiers {
        // Tiers close up towards the top, where the fronds are short.
        let up = 1.0 - (1.0 - fi(t) / fi(tiers)).powf(1.5);
        let y = clear + (height * 0.96 - clear) * up;
        let long = reach * (1.0 - up).powf(0.85) * rng.range(0.88, 1.1) + 0.14;
        let droop = 0.72 - 0.40 * up;
        let count = if up < 0.45 {
            9
        } else if up < 0.8 {
            7
        } else {
            6
        };
        turn += 2.4 + rng.range(-0.2, 0.2);
        for k in 0..count {
            let a = turn + TAU * (fi(k) + rng.range(-0.18, 0.18)) / fi(count);
            let l = long * rng.range(0.78, 1.12);
            let (dir, side) = (
                Vec3::new(a.cos(), 0.0, a.sin()),
                Vec3::new(-a.sin(), 0.0, a.cos()),
            );
            let wide = l * PI / fi(count) * 1.15;
            let root = Vec3::Y * (y + l * 0.42 + 0.12);
            let ridge = dir * l * 0.60 + Vec3::Y * (y - l * droop * 0.42);
            let end = dir * l + Vec3::Y * (y - l * droop * 0.80 + rng.range(-0.06, 0.06));
            let flank = dir * l * 0.62 + Vec3::Y * (y - l * (droop * 0.42 + 0.20));
            let (left, right) = (flank + side * wide, flank - side * wide);
            let glow = rng.range(0.86, 1.14);
            let (cr, cm, ct, ce) = (deep, mid * glow, tip * glow, mid * glow * 0.8);
            let soft = |p: Vec3| {
                (Vec3::new(p.x, 0.0, p.z).normalize_or_zero() + Vec3::Y * 0.7).normalize()
            };
            let (nl, nr) = (
                (soft(left) + side * 0.6).normalize(),
                (soft(right) - side * 0.6).normalize(),
            );
            let n_mid = (dir * 0.5 + Vec3::Y).normalize();
            out.tri_soft([root, left, ridge], [n_mid, nl, n_mid], [cr, ce, cm]);
            out.tri_soft([root, ridge, right], [n_mid, n_mid, nr], [cr, cm, ce]);
            out.tri_soft([ridge, left, end], [n_mid, nl, soft(end)], [cm, ce, ct]);
            out.tri_soft([ridge, end, right], [n_mid, soft(end), nr], [cm, ct, ce]);
            let core = Vec3::Y * (y - l * 0.02);
            out.tri([core, end, left], deep * 0.8);
            out.tri([core, right, end], deep * 0.8);
        }
    }
    // The leader: a slim shoot above the last tier.
    out.tube(
        &[
            (Vec3::Y * (height * 0.93), 0.16, mid),
            (Vec3::Y * height, 0.015, tip),
        ],
        5,
    );
    out
}

/// A unit icosahedron: 12 corners, 20 faces.
fn icosahedron() -> (Vec<Vec3>, [[usize; 3]; 20]) {
    let g = f32::midpoint(1.0, 5.0_f32.sqrt());
    let points: Vec<Vec3> = [
        (-1.0, g, 0.0),
        (1.0, g, 0.0),
        (-1.0, -g, 0.0),
        (1.0, -g, 0.0),
        (0.0, -1.0, g),
        (0.0, 1.0, g),
        (0.0, -1.0, -g),
        (0.0, 1.0, -g),
        (g, 0.0, -1.0),
        (g, 0.0, 1.0),
        (-g, 0.0, -1.0),
        (-g, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let faces = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    (points, faces)
}

/// One ball of foliage in a crown.
#[derive(Debug, Clone, Copy)]
struct Puff {
    at: Vec3,
    r: f32,
    tone: f32,
}

/// How a crown is dressed.
struct Leaves {
    /// Colour deep inside, on the skin, and of the sunlit clump tips.
    colors: [Vec3; 3],
    /// Leaf clumps per puff.
    clumps: usize,
    /// Clump length, metres.
    size: f32,
    /// Pull downwards on the clumps, for hanging twigs.
    hang: f32,
    /// Size of the dark core that stops the eye, as a share of the puff.
    core: f32,
}

/// Clumps of leaves laid like loose shingles over dark cores. Each clump is a bent
/// lozenge: dark at the root, light at the tip, so a crown has texture at eye height and
/// a mottled, ragged outline from above.
fn crown(out: &mut MeshData, puffs: &[Puff], look: &Leaves, rng: &mut Lcg) {
    let (points, faces) = icosahedron();
    let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
    let mut center = Vec3::ZERO;
    for p in puffs {
        low = low.min(p.at.y - p.r);
        high = high.max(p.at.y + p.r);
        center += p.at / fi(puffs.len());
    }
    let reach = puffs
        .iter()
        .map(|p| p.at.distance(center) + p.r)
        .fold(0.1, f32::max);
    let hidden = |p: Vec3, own: usize| {
        puffs
            .iter()
            .enumerate()
            .any(|(k, q)| k != own && p.distance(q.at) < q.r * 0.80)
    };
    let [deep, skin, sun] = look.colors;
    let light = |p: Vec3| {
        let up = ((p.y - low) / (high - low).max(0.1)).clamp(0.0, 1.0);
        let away = (p.distance(center) / reach).clamp(0.0, 1.0);
        (away.powi(2) * 0.7 + up * 0.6 - 0.12).clamp(0.0, 1.0)
    };
    for (own, puff) in puffs.iter().enumerate() {
        let normal =
            |p: Vec3| ((p - puff.at) / puff.r + (p - center) / reach * 0.8).normalize_or_zero();
        for f in faces {
            let p = f.map(|k| puff.at + points[k] * puff.r * look.core);
            if !hidden((p[0] + p[1] + p[2]) / 3.0, own) {
                out.tri_soft(p, p.map(normal), [deep; 3]);
            }
        }
        for k in 0..look.clumps {
            let h = 1.0 - 1.86 * (fi(k) + rng.unit()) / fi(look.clumps);
            let a = 2.399_963 * fi(k) + rng.range(-0.4, 0.4);
            let flat = (1.0 - h * h).max(0.0).sqrt();
            let d = Vec3::new(flat * a.cos(), h, flat * a.sin());
            let at = puff.at + d * puff.r * rng.range(0.84, 1.06);
            if hidden(at, own) {
                continue;
            }
            clump(
                out,
                at,
                d,
                puff.tone,
                (look, &normal),
                (light(at), deep, skin, sun),
                rng,
            );
        }
    }
}

/// One leaf clump at `at`, standing off the direction `d`.
fn clump(
    out: &mut MeshData,
    at: Vec3,
    d: Vec3,
    tone: f32,
    (look, normal): (&Leaves, &dyn Fn(Vec3) -> Vec3),
    (light, deep, skin, sun): (f32, Vec3, Vec3, Vec3),
    rng: &mut Lcg,
) {
    let size = look.size * rng.range(0.7, 1.3);
    // The plate looks outwards and a little up, tilted at random.
    let face = (d
        + Vec3::Y * 0.25
        + Vec3::new(
            rng.range(-0.55, 0.55),
            rng.range(-0.45, 0.45),
            rng.range(-0.55, 0.55),
        ))
    .normalize_or_zero();
    let spin = rng.range(0.0, TAU);
    let free = face.any_orthonormal_vector();
    let any = free * spin.cos() + face.cross(free) * spin.sin();
    let along = (any * (1.0 - look.hang) - Vec3::Y * look.hang * 1.6 + d * 0.25)
        .reject_from_normalized(face)
        .normalize_or_zero();
    let across = face.cross(along);
    let root = at - along * size * 0.5;
    let tip = at + along * size * 0.62;
    let wide = size * rng.range(0.36, 0.52);
    let left = at + across * wide - face * size * 0.16;
    let right = at - across * wide - face * size * 0.16;
    let shade = rng.range(0.84, 1.14) * tone;
    let body = deep.lerp(skin, light) * shade;
    let edge = body.lerp(sun * shade, 0.25 + 0.55 * light * (0.5 + 0.5 * d.y));
    let dark = deep.lerp(body, 0.55);
    for (p, c) in [
        ([root, right, tip], [dark, body, edge]),
        ([root, tip, left], [dark, edge, body]),
    ] {
        let turned = (p[1] - p[0]).cross(p[2] - p[0]).dot(face) < 0.0;
        let (p, c) = if turned {
            ([p[0], p[2], p[1]], [c[0], c[2], c[1]])
        } else {
            (p, c)
        };
        out.tri_soft(p, p.map(|q| normal(q) + face * 0.35), c);
    }
}

/// A broad crown of foliage clusters on a forked trunk.
fn broadleaf(rng: &mut Lcg) -> MeshData {
    let mut out = MeshData::default();
    let height = rng.range(7.8, 11.0);
    let wide = height * rng.range(0.29, 0.35);
    let tall = height * rng.range(0.345, 0.40);
    let middle = Vec3::new(rng.range(-0.3, 0.3), height - tall, rng.range(-0.3, 0.3));
    let bark = Vec3::new(0.31, 0.25, 0.20);
    let fork = Vec3::new(
        middle.x * 0.4,
        height * rng.range(0.19, 0.26),
        middle.z * 0.4,
    );
    out.tube(
        &[
            (Vec3::new(0.0, -0.4, 0.0), 0.52, bark * 0.75),
            (Vec3::new(0.0, 0.5, 0.0), 0.34, bark * 0.9),
            (fork, 0.27, bark),
        ],
        7,
    );
    let count = 11 + rng.pick(4);
    let mut puffs = vec![Puff {
        at: middle - Vec3::Y * tall * 0.05,
        r: wide * 0.62,
        tone: 0.6,
    }];
    let spin = rng.range(0.0, TAU);
    for k in 0..count {
        // Spread over the sphere, but leave the very bottom open for the limbs.
        let h = 0.98 - 1.42 * (fi(k) + 0.5) / fi(count);
        let a = spin + 2.399_963 * fi(k) + rng.range(-0.25, 0.25);
        let flat = (1.0 - h * h).max(0.0).sqrt();
        let push = rng.range(0.60, 0.78);
        let at = middle + Vec3::new(flat * a.cos() * wide, h * tall, flat * a.sin() * wide) * push;
        puffs.push(Puff {
            at,
            r: wide * rng.range(0.36, 0.50),
            tone: rng.range(0.90, 1.10),
        });
    }
    for puff in puffs.iter().skip(count - 4) {
        out.tube(
            &[
                (fork - Vec3::Y * 0.2, 0.17, bark),
                (fork.lerp(puff.at, 0.75), 0.06, bark * 0.8),
            ],
            4,
        );
    }
    let hue = rng.unit();
    let skin = Vec3::new(0.245, 0.375, 0.135).lerp(Vec3::new(0.325, 0.41, 0.15), hue);
    let look = Leaves {
        colors: [
            Vec3::new(0.075, 0.125, 0.055),
            skin,
            skin * 1.28 + Vec3::new(0.05, 0.04, 0.0),
        ],
        clumps: 74,
        size: height * 0.080,
        hang: 0.12,
        core: 0.80,
    };
    crown(&mut out, &puffs, &look, rng);
    out
}

/// White bark with dark scars, a light crown with gaps, twigs that hang.
fn birch(rng: &mut Lcg) -> MeshData {
    let mut out = MeshData::default();
    let height = rng.range(8.0, 10.8);
    let lean = Vec3::new(rng.range(-0.5, 0.5), 0.0, rng.range(-0.5, 0.5));
    let spine = |up: f32| Vec3::Y * height * up + lean * up * up;
    let white = Vec3::new(0.90, 0.89, 0.85);
    let mut path = vec![(Vec3::new(0.0, -0.4, 0.0), 0.27, Vec3::new(0.20, 0.18, 0.16))];
    let rings = 13;
    for k in 0..rings {
        let up = 0.035 + 0.85 * fi(k) / fi(rings - 1);
        let scar = k > 0 && rng.unit() < 0.32;
        let color = if k == 0 {
            Vec3::new(0.38, 0.36, 0.33)
        } else if scar {
            Vec3::new(0.24, 0.23, 0.22)
        } else {
            white
        };
        path.push((spine(up), 0.215 * (1.0 - up) + 0.035, color));
        if scar {
            path.push((spine(up + 0.008), 0.215 * (1.0 - up) + 0.034, white));
        }
    }
    out.tube(&path, 6);
    let mut puffs = Vec::new();
    let count = 12 + rng.pick(3);
    let spin = rng.range(0.0, TAU);
    for k in 0..count {
        let up = 0.36 + 0.58 * fi(k) / fi(count - 1);
        let belly = (PI * ((up - 0.27) / 0.78).clamp(0.0, 1.0)).sin().powf(0.7);
        let a = spin + 2.399_963 * fi(k) + rng.range(-0.3, 0.3);
        let away = height * 0.135 * belly * rng.range(0.75, 1.15);
        let at = spine(up) + Vec3::new(a.cos() * away, 0.0, a.sin() * away);
        puffs.push(Puff {
            at,
            r: height * rng.range(0.062, 0.088) * (0.55 + 0.6 * belly),
            tone: rng.range(0.9, 1.12),
        });
        if k % 2 == 0 {
            out.tube(
                &[
                    (spine(up - 0.06), 0.05, white * 0.8),
                    (at, 0.02, Vec3::new(0.4, 0.36, 0.32)),
                ],
                3,
            );
        }
    }
    let look = Leaves {
        colors: [
            Vec3::new(0.17, 0.23, 0.08),
            Vec3::new(0.40, 0.48, 0.19),
            Vec3::new(0.58, 0.63, 0.29),
        ],
        clumps: 44,
        size: height * 0.064,
        hang: 0.72,
        core: 0.45,
    };
    crown(&mut out, &puffs, &look, rng);
    out
}

/// One vine on its stake.
#[must_use]
pub fn vine(seed: u32) -> MeshData {
    let mut rng = Lcg(seed.wrapping_mul(3571).wrapping_add(5));
    let mut out = MeshData::default();
    let wood = Vec3::new(0.40, 0.31, 0.22);
    out.tube(
        &[(Vec3::Y * -0.3, 0.05, wood), (Vec3::Y * 1.5, 0.04, wood)],
        3,
    );
    let puffs = [
        Puff {
            at: Vec3::new(-0.16, 0.66, 0.0),
            r: 0.36,
            tone: 0.95,
        },
        Puff {
            at: Vec3::new(0.14, 1.04, 0.0),
            r: 0.33,
            tone: 1.08,
        },
    ];
    let look = Leaves {
        colors: [
            Vec3::new(0.12, 0.18, 0.07),
            Vec3::new(0.31, 0.43, 0.15),
            Vec3::new(0.45, 0.55, 0.22),
        ],
        clumps: 13,
        size: 0.40,
        hang: 0.2,
        core: 0.75,
    };
    crown(&mut out, &puffs, &look, &mut rng);
    out
}

/// A few puffs sitting on the ground.
fn bush(rng: &mut Lcg) -> MeshData {
    let mut out = MeshData::default();
    let count = 4 + rng.pick(2);
    let spin = rng.range(0.0, TAU);
    let puffs: Vec<Puff> = (0..count)
        .map(|k| {
            let a = spin + TAU * fi(k) / fi(count);
            let r = rng.range(0.55, 0.85);
            Puff {
                at: Vec3::new(a.cos() * 0.62, r * 0.55, a.sin() * 0.62),
                r,
                tone: rng.range(0.92, 1.08),
            }
        })
        .collect();
    let skin = Vec3::new(0.27, 0.37, 0.15).lerp(Vec3::new(0.36, 0.42, 0.17), rng.unit());
    let look = Leaves {
        colors: [Vec3::new(0.09, 0.14, 0.06), skin, skin * 1.3],
        clumps: 38,
        size: 0.52,
        hang: 0.05,
        core: 0.82,
    };
    crown(&mut out, &puffs, &look, rng);
    out
}

// ---------------------------------------------------------------------------------------
// Houses
// ---------------------------------------------------------------------------------------

/// One house. It stands on the origin with its front towards -z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HouseSpec {
    /// Along the street, metres.
    pub width: f32,
    /// Away from the street, metres.
    pub depth: f32,
    /// 1 or 2 full floors under the roof.
    pub floors: u8,
    /// The gable looks at the street (the ridge runs away from it).
    pub gable_front: bool,
    /// Colours, pitch, chimney and which windows are lit.
    pub seed: u32,
}

/// A house in three meshes, because the glass has its own materials.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HouseMesh {
    /// Walls, roof, timber, frames, shutters, chimney.
    pub body: MeshData,
    /// Panes of rooms with the light on at night.
    pub lit: MeshData,
    /// Panes of rooms that stay dark.
    pub dark: MeshData,
    /// Height of the roof ridge.
    pub ridge: f32,
    /// Height of the chimney top.
    pub chimney: f32,
}

/// How far balconies and steps reach in front of the wall.
pub const HOUSE_FRONT: f32 = 1.25;
/// Roof overhang at the eaves and the gable ends.
pub const HOUSE_EAVES: f32 = 0.7;
/// Longer than this is a public building, not a home: no balcony.
const LONG_HOUSE: f32 = 14.0;
const FLOOR: f32 = 2.75;
const PLINTH: f32 = 0.45;

/// A wall to hang things on: origin at its foot, right and outward directions.
#[derive(Clone, Copy)]
struct Wall {
    foot: Vec3,
    right: Vec3,
    out: Vec3,
    width: f32,
}

impl Wall {
    fn at(&self, r: f32, y: f32, n: f32) -> Vec3 {
        self.foot + self.right * r + Vec3::Y * y + self.out * n
    }

    /// A box on the wall: range to the right, up, and outwards.
    fn slab(&self, m: &mut MeshData, r: (f32, f32), y: (f32, f32), n: (f32, f32), c: Vec3) {
        let ring = |h: f32| {
            [
                self.at(r.0, h, n.0),
                self.at(r.1, h, n.0),
                self.at(r.1, h, n.1),
                self.at(r.0, h, n.1),
            ]
        };
        m.hexa(ring(y.0), ring(y.1), c);
    }

    /// A flat rectangle just off the wall.
    fn pane(&self, m: &mut MeshData, r: (f32, f32), y: (f32, f32), n: f32, c: Vec3) {
        let q = [
            self.at(r.0, y.0, n),
            self.at(r.1, y.0, n),
            self.at(r.1, y.1, n),
            self.at(r.0, y.1, n),
        ];
        m.quad_facing(q, self.out, c);
    }
}

struct HousePaint {
    plaster: Vec3,
    timber: Vec3,
    trim: Vec3,
    shutter: Vec3,
    roof: Vec3,
    clad: bool,
    flowers: Vec3,
}

fn house_paint(rng: &mut Lcg) -> HousePaint {
    let pick = |rng: &mut Lcg, all: &[(f32, f32, f32)]| {
        all.get(rng.pick(all.len()))
            .map_or(Vec3::ONE, |&(r, g, b)| Vec3::new(r, g, b))
    };
    HousePaint {
        plaster: pick(
            rng,
            &[
                (0.90, 0.86, 0.76),
                (0.93, 0.91, 0.86),
                (0.87, 0.76, 0.58),
                (0.84, 0.68, 0.55),
                (0.78, 0.79, 0.70),
                (0.88, 0.80, 0.62),
            ],
        ),
        timber: pick(
            rng,
            &[(0.33, 0.21, 0.13), (0.40, 0.26, 0.16), (0.27, 0.18, 0.12)],
        ),
        trim: Vec3::new(0.90, 0.88, 0.82),
        shutter: pick(
            rng,
            &[
                (0.20, 0.32, 0.22),
                (0.42, 0.15, 0.12),
                (0.36, 0.24, 0.15),
                (0.24, 0.33, 0.42),
            ],
        ),
        roof: pick(
            rng,
            &[
                (0.50, 0.24, 0.17),
                (0.44, 0.21, 0.16),
                (0.55, 0.30, 0.20),
                (0.31, 0.30, 0.31),
                (0.38, 0.26, 0.20),
            ],
        ),
        clad: rng.unit() < 0.4,
        flowers: pick(
            rng,
            &[(0.72, 0.12, 0.14), (0.80, 0.30, 0.42), (0.85, 0.55, 0.20)],
        ),
    }
}

/// Build one house.
#[must_use]
pub fn house(spec: &HouseSpec) -> HouseMesh {
    let mut rng = Lcg(spec.seed.wrapping_mul(40_503).wrapping_add(77));
    for _ in 0..5 {
        rng.unit();
    }
    let paint = house_paint(&mut rng);
    let mut out = HouseMesh::default();
    let (hx, hz) = (spec.width / 2.0, spec.depth / 2.0);
    let eaves = PLINTH + FLOOR * f32::from(spec.floors) + 0.25;
    // `along` runs with the ridge, `half` is half the span under the two slopes.
    let (along, half) = if spec.gable_front { (hz, hx) } else { (hx, hz) };
    let pitch = rng.range(0.66, 0.88);
    let apex = eaves + pitch * half;
    let place = |a: f32, y: f32, c: f32| {
        if spec.gable_front {
            Vec3::new(c, y, a)
        } else {
            Vec3::new(a, y, c)
        }
    };
    shell(&mut out.body, spec, &paint, (eaves, apex, half), &place);
    out.ridge = roof(
        &mut out.body,
        &paint,
        (along, half, eaves, pitch),
        &place,
        &mut rng,
    );
    out.chimney = chimney(
        &mut out.body,
        (along, half, eaves, out.ridge),
        &place,
        &mut rng,
    );
    let walls = [
        (
            Vec3::new(0.0, 0.0, -hz),
            Vec3::NEG_X,
            Vec3::NEG_Z,
            spec.width,
        ),
        (Vec3::new(0.0, 0.0, hz), Vec3::X, Vec3::Z, spec.width),
        (Vec3::new(-hx, 0.0, 0.0), Vec3::Z, Vec3::NEG_X, spec.depth),
        (Vec3::new(hx, 0.0, 0.0), Vec3::NEG_Z, Vec3::X, spec.depth),
    ]
    .map(|(foot, right, out, width)| Wall {
        foot,
        right,
        out,
        width,
    });
    for (k, wall) in walls.iter().enumerate() {
        let gable = (k < 2) == spec.gable_front;
        facade(
            &mut out,
            wall,
            spec.floors,
            &paint,
            (k == 0, gable),
            &mut rng,
        );
    }
    if spec.width > LONG_HOUSE {
        // A station building has no balcony.
    } else if spec.floors >= 2 {
        balcony(
            &mut out.body,
            &walls[0],
            PLINTH + FLOOR,
            spec.width * 0.36,
            &paint,
        );
    } else if spec.gable_front {
        balcony(
            &mut out.body,
            &walls[0],
            PLINTH + FLOOR,
            spec.width * 0.24,
            &paint,
        );
    }
    out
}

/// Plinth, one band of wall per floor, and the gable triangles.
fn shell(
    m: &mut MeshData,
    spec: &HouseSpec,
    paint: &HousePaint,
    (eaves, apex, half): (f32, f32, f32),
    place: &dyn Fn(f32, f32, f32) -> Vec3,
) {
    let (hx, hz) = (spec.width / 2.0, spec.depth / 2.0);
    let ring = |y: f32, grow: f32| {
        [
            Vec3::new(-hx - grow, y, -hz - grow),
            Vec3::new(hx + grow, y, -hz - grow),
            Vec3::new(hx + grow, y, hz + grow),
            Vec3::new(-hx - grow, y, hz + grow),
        ]
    };
    m.hexa(
        ring(-0.8, 0.06),
        ring(PLINTH, 0.06),
        Vec3::new(0.47, 0.45, 0.42),
    );
    let split = if spec.floors >= 2 {
        PLINTH + FLOOR
    } else {
        eaves
    };
    let mut band = |y0: f32, y1: f32, c: Vec3| {
        let (a, b) = (ring(y0, 0.0), ring(y1, 0.0));
        for k in 0..4 {
            let j = (k + 1) % 4;
            let mid = (a[k] + a[j]) / 2.0;
            m.quad_facing([a[k], a[j], b[j], b[k]], Vec3::new(mid.x, 0.0, mid.z), c);
        }
    };
    let upper = if paint.clad {
        paint.timber * 1.25
    } else {
        paint.plaster
    };
    band(PLINTH, split, paint.plaster);
    if split < eaves {
        band(split, eaves, upper);
    }
    let along = if spec.gable_front { hz } else { hx };
    for end in [-along, along] {
        let (a, b, c) = (
            place(end, eaves, -half),
            place(end, eaves, half),
            place(end, apex, 0.0),
        );
        let out = place(end, 0.0, 0.0);
        if (b - a).cross(c - a).dot(out) < 0.0 {
            m.tri([b, a, c], upper);
        } else {
            m.tri([a, b, c], upper);
        }
    }
}

/// Two slabs with tiled tops, timber edges, and a ridge cap. Returns the ridge height.
fn roof(
    m: &mut MeshData,
    paint: &HousePaint,
    (along, half, eaves, pitch): (f32, f32, f32, f32),
    place: &dyn Fn(f32, f32, f32) -> Vec3,
    rng: &mut Lcg,
) -> f32 {
    let thick = 0.24;
    let (a1, c1) = (along + HOUSE_EAVES * 0.85, half + HOUSE_EAVES);
    let under = |c: f32| eaves + pitch * (half - c);
    let rows = 11_usize;
    let mut columns = 1_usize;
    while fi(columns) * 1.2 < 2.0 * a1 {
        columns += 1;
    }
    for side in [-1.0_f32, 1.0] {
        let point = |a: f32, c: f32, lift: f32| place(a, under(c) + lift, c * side);
        let up = place(0.0, 1.0, side * pitch);
        for r in 0..rows {
            let (c_low, c_high) = (
                c1 * fi(rows - r) / fi(rows),
                c1 * fi(rows - r - 1) / fi(rows),
            );
            for k in 0..columns {
                let (l, r) = (
                    -a1 + 2.0 * a1 * fi(k) / fi(columns),
                    -a1 + 2.0 * a1 * fi(k + 1) / fi(columns),
                );
                let tone = paint.roof * rng.range(0.90, 1.10);
                // Each course stands a little proud of the one above it.
                let (lip, top) = (thick + 0.05, thick);
                let q = [
                    point(l, c_low, lip),
                    point(r, c_low, lip),
                    point(r, c_high, top),
                    point(l, c_high, top),
                ];
                m.quad_facing(q, up, tone);
                let edge = [
                    point(l, c_low, lip),
                    point(r, c_low, lip),
                    point(r, c_low, top - 0.01),
                    point(l, c_low, top - 0.01),
                ];
                m.quad_facing(edge, place(0.0, 0.0, side), paint.roof * 0.74);
            }
        }
        // Underside and the timber edges.
        let soffit = [
            point(-a1, 0.0, 0.0),
            point(a1, 0.0, 0.0),
            point(a1, c1, 0.0),
            point(-a1, c1, 0.0),
        ];
        m.quad_facing(soffit, -up, paint.timber * 0.8);
        let fascia = [
            point(-a1, c1, 0.0),
            point(a1, c1, 0.0),
            point(a1, c1, thick),
            point(-a1, c1, thick),
        ];
        m.quad_facing(fascia, place(0.0, 0.0, side), paint.timber);
        for end in [-1.0_f32, 1.0] {
            let board = |a: f32, c: f32, lift: f32| point(end * a, c, lift);
            let foot = [
                board(a1 - 0.02, 0.0, -0.08),
                board(a1 - 0.02, c1, -0.08),
                board(a1 + 0.07, c1, -0.08),
                board(a1 + 0.07, 0.0, -0.08),
            ];
            let head = [
                board(a1 - 0.02, 0.0, thick + 0.07),
                board(a1 - 0.02, c1, thick + 0.07),
                board(a1 + 0.07, c1, thick + 0.07),
                board(a1 + 0.07, 0.0, thick + 0.07),
            ];
            m.hexa(foot, head, paint.timber);
        }
    }
    let ridge = under(0.0) + thick + 0.12;
    let cap = |y: f32, c: f32| {
        [
            place(-a1, y, -c),
            place(a1, y, -c),
            place(a1, y, c),
            place(-a1, y, c),
        ]
    };
    m.hexa(cap(ridge - 0.26, 0.24), cap(ridge, 0.09), paint.roof * 0.8);
    ridge
}

/// A plastered stack with a slab on top. Returns its top.
fn chimney(
    m: &mut MeshData,
    (along, half, eaves, ridge): (f32, f32, f32, f32),
    place: &dyn Fn(f32, f32, f32) -> Vec3,
    rng: &mut Lcg,
) -> f32 {
    let a = along * rng.range(0.25, 0.6) * if rng.next_bool() { 1.0 } else { -1.0 };
    let c = half * rng.range(0.18, 0.34) * if rng.next_bool() { 1.0 } else { -1.0 };
    let top = ridge + rng.range(0.7, 1.05);
    let mut stack = |y0: f32, y1: f32, r: f32, color: Vec3| {
        let ring = |y: f32| {
            [
                place(a - r, y, c - r),
                place(a + r, y, c - r),
                place(a + r, y, c + r),
                place(a - r, y, c + r),
            ]
        };
        m.hexa(ring(y0), ring(y1), color);
    };
    let brick = if rng.next_bool() {
        Vec3::new(0.52, 0.31, 0.24)
    } else {
        Vec3::new(0.74, 0.70, 0.62)
    };
    stack(eaves, top - 0.24, 0.36, brick);
    stack(top - 0.24, top - 0.12, 0.46, Vec3::new(0.56, 0.54, 0.50));
    stack(top - 0.12, top, 0.24, Vec3::new(0.16, 0.14, 0.13));
    top
}

/// Doors and windows of one wall. `flags` is (street side, gable end).
fn facade(
    out: &mut HouseMesh,
    wall: &Wall,
    floors: u8,
    paint: &HousePaint,
    flags: (bool, bool),
    rng: &mut Lcg,
) {
    let (front, gable) = flags;
    let mut n = 1_usize;
    let room = if front || !gable { 2.35 } else { 3.2 };
    while fi(n + 1) * room < wall.width {
        n += 1;
    }
    let door = front.then_some(n / 2);
    for floor in 0..floors {
        let y = PLINTH + FLOOR * f32::from(floor) + 0.85;
        for k in 0..n {
            let r = -wall.width / 2.0 + wall.width * (fi(k) + 0.5) / fi(n);
            if door == Some(k) && (floor == 0 || wall.width <= LONG_HOUSE) {
                if floor == 0 {
                    front_door(out, wall, r, paint, rng);
                } else {
                    balcony_door(out, wall, r, y - 0.85, paint, rng);
                }
            } else {
                window(out, wall, (r, y), (0.92, 1.2), paint, rng);
            }
        }
    }
    if gable {
        let y = PLINTH + FLOOR * f32::from(floors) + 0.6;
        if front && floors == 1 {
            balcony_door(out, wall, 0.0, PLINTH + FLOOR, paint, rng);
        } else {
            window(out, wall, (0.0, y), (0.8, 0.95), paint, rng);
        }
    }
}

fn glass<'a>(out: &'a mut HouseMesh, rng: &mut Lcg) -> &'a mut MeshData {
    if rng.unit() < 0.66 {
        &mut out.lit
    } else {
        &mut out.dark
    }
}

/// Glass, frame, glazing bars, sill and a pair of shutters. `(r, y)` is the middle of the
/// lower edge.
fn window(
    out: &mut HouseMesh,
    wall: &Wall,
    (r, y): (f32, f32),
    (w, h): (f32, f32),
    paint: &HousePaint,
    rng: &mut Lcg,
) {
    let hw = w / 2.0;
    wall.pane(
        glass(out, rng),
        (r - hw, r + hw),
        (y, y + h),
        0.03,
        Vec3::ONE,
    );
    let m = &mut out.body;
    let t = 0.11;
    for (rr, yy) in [
        ((r - hw - t, r - hw), (y, y + h)),
        ((r + hw, r + hw + t), (y, y + h)),
        ((r - hw - t, r + hw + t), (y + h, y + h + t)),
    ] {
        wall.slab(m, rr, yy, (-0.02, 0.10), paint.trim);
    }
    wall.pane(m, (r - 0.035, r + 0.035), (y, y + h), 0.055, paint.trim);
    wall.pane(
        m,
        (r - hw, r + hw),
        (y + h * 0.62, y + h * 0.62 + 0.06),
        0.06,
        paint.trim,
    );
    wall.slab(
        m,
        (r - hw - 0.18, r + hw + 0.18),
        (y - 0.10, y),
        (-0.02, 0.20),
        paint.trim * 0.92,
    );
    for side in [-1.0_f32, 1.0] {
        let (a, b) = (r + side * (hw + t + 0.02), r + side * (hw + t + 0.44));
        wall.slab(
            m,
            (a.min(b), a.max(b)),
            (y - 0.02, y + h + 0.05),
            (-0.02, 0.07),
            paint.shutter,
        );
    }
    if wall.out.z < -0.5 && rng.unit() < 0.45 {
        flower_box(m, wall, (r - hw, r + hw), y, (0.05, 0.32), paint);
    }
}

fn flower_box(
    m: &mut MeshData,
    wall: &Wall,
    r: (f32, f32),
    y: f32,
    n: (f32, f32),
    paint: &HousePaint,
) {
    wall.slab(m, r, (y - 0.02, y + 0.14), n, paint.timber);
    let mid = f32::midpoint(n.0, n.1);
    let mut a = r.0 + 0.08;
    let mut k = 0_usize;
    while a < r.1 - 0.04 {
        let color = if k % 3 == 2 {
            Vec3::new(0.22, 0.36, 0.14)
        } else {
            paint.flowers
        };
        let lift = [0.27, 0.32, 0.24][k % 3];
        wall.slab(
            m,
            (a - 0.07, a + 0.07),
            (y + 0.13, y + lift),
            (mid - 0.10, mid + 0.12),
            color,
        );
        a += 0.16;
        k += 1;
    }
}

fn front_door(out: &mut HouseMesh, wall: &Wall, r: f32, paint: &HousePaint, rng: &mut Lcg) {
    let y = PLINTH;
    // A little fanlight, always lit: someone is home.
    let _ = rng.unit();
    wall.pane(
        &mut out.lit,
        (r - 0.42, r + 0.42),
        (y + 2.02, y + 2.28),
        0.06,
        Vec3::ONE,
    );
    let m = &mut out.body;
    wall.slab(
        m,
        (r - 0.5, r + 0.5),
        (y, y + 1.98),
        (-0.02, 0.05),
        paint.timber * 1.1,
    );
    for (rr, yy) in [
        ((r - 0.64, r - 0.5), (y, y + 2.32)),
        ((r + 0.5, r + 0.64), (y, y + 2.32)),
        ((r - 0.64, r + 0.64), (y + 2.32, y + 2.46)),
    ] {
        wall.slab(m, rr, yy, (-0.02, 0.12), paint.trim);
    }
    let stone = Vec3::new(0.56, 0.54, 0.50);
    wall.slab(m, (r - 0.85, r + 0.85), (-0.3, y), (0.0, 0.62), stone);
    wall.slab(
        m,
        (r - 0.85, r + 0.85),
        (-0.3, y * 0.5),
        (0.62, 1.0),
        stone * 0.94,
    );
}

fn balcony_door(
    out: &mut HouseMesh,
    wall: &Wall,
    r: f32,
    y: f32,
    paint: &HousePaint,
    rng: &mut Lcg,
) {
    wall.pane(
        glass(out, rng),
        (r - 0.55, r + 0.55),
        (y + 0.12, y + 2.1),
        0.03,
        Vec3::ONE,
    );
    let m = &mut out.body;
    for (rr, yy) in [
        ((r - 0.67, r - 0.55), (y, y + 2.1)),
        ((r + 0.55, r + 0.67), (y, y + 2.1)),
        ((r - 0.67, r + 0.67), (y + 2.1, y + 2.22)),
        ((r - 0.05, r + 0.05), (y, y + 2.1)),
    ] {
        wall.slab(m, rr, yy, (-0.02, 0.09), paint.trim);
    }
}

/// Timber balcony on brackets, boarded front, flowers on the rail.
fn balcony(m: &mut MeshData, wall: &Wall, y: f32, half: f32, paint: &HousePaint) {
    let deep = HOUSE_FRONT - 0.2;
    let wood = paint.timber;
    wall.slab(m, (-half, half), (y - 0.16, y), (0.0, deep), wood * 0.9);
    for r in [-half + 0.2, 0.0, half - 0.2] {
        wall.slab(
            m,
            (r - 0.07, r + 0.07),
            (y - 0.34, y - 0.16),
            (0.0, deep * 0.8),
            wood * 0.75,
        );
    }
    let rail = wood * 1.2;
    wall.slab(
        m,
        (-half, half),
        (y + 0.92, y + 1.0),
        (deep - 0.12, deep + 0.02),
        rail,
    );
    wall.slab(
        m,
        (-half, half),
        (y + 0.12, y + 0.18),
        (deep - 0.08, deep - 0.02),
        rail,
    );
    for side in [-half + 0.05, half - 0.05] {
        wall.slab(
            m,
            (side - 0.05, side + 0.05),
            (y + 0.92, y + 1.0),
            (0.0, deep),
            rail,
        );
        wall.slab(
            m,
            (side - 0.03, side + 0.03),
            (y, y + 0.92),
            (0.05, deep - 0.1),
            wood * 1.05,
        );
    }
    let mut r = -half + 0.16;
    while r < half - 0.1 {
        wall.slab(
            m,
            (r - 0.075, r + 0.075),
            (y + 0.05, y + 0.93),
            (deep - 0.07, deep - 0.03),
            wood * 1.1,
        );
        r += 0.23;
    }
    flower_box(
        m,
        wall,
        (-half + 0.15, half - 0.15),
        y + 0.86,
        (deep + 0.02, deep + 0.22),
        paint,
    );
}

/// The village church: origin in the middle of the nave, tower towards -z, ridge along z.
#[must_use]
pub fn church() -> HouseMesh {
    let mut out = HouseMesh::default();
    let mut rng = Lcg(1734);
    let white = Vec3::new(0.91, 0.89, 0.83);
    let ochre = Vec3::new(0.80, 0.66, 0.42);
    let paint = HousePaint {
        plaster: white,
        timber: Vec3::new(0.36, 0.25, 0.17),
        trim: ochre,
        shutter: ochre,
        roof: Vec3::new(0.48, 0.23, 0.17),
        clad: false,
        flowers: Vec3::ONE,
    };
    let (hx, hz, eaves, pitch) = (5.0_f32, 10.0_f32, 8.4_f32, 1.0_f32);
    let place = |a: f32, y: f32, c: f32| Vec3::new(c, y, a);
    let nave = HouseSpec {
        width: 2.0 * hx,
        depth: 2.0 * hz,
        floors: 1,
        gable_front: true,
        seed: 0,
    };
    shell(
        &mut out.body,
        &nave,
        &paint,
        (eaves, eaves + pitch * hx, hx),
        &place,
    );
    out.ridge = roof(
        &mut out.body,
        &paint,
        (hz, hx, eaves, pitch),
        &place,
        &mut rng,
    );
    let wall = |foot: Vec3, right: Vec3, out: Vec3, width: f32| Wall {
        foot,
        right,
        out,
        width,
    };
    // Four tall windows and pilasters on each side of the nave.
    for w in [
        wall(Vec3::NEG_X * hx, Vec3::Z, Vec3::NEG_X, 2.0 * hz),
        wall(Vec3::X * hx, Vec3::NEG_Z, Vec3::X, 2.0 * hz),
    ] {
        for k in 0..4 {
            let r = w.width * ((fi(k) + 0.5) / 4.0 - 0.5);
            tall_window(&mut out, &w, r, (2.2, 6.2), 0.62, ochre);
        }
        for k in 0..5 {
            let r = (w.width - 0.7) * (fi(k) / 4.0 - 0.5);
            let y = (PLINTH, eaves - 0.1);
            w.slab(&mut out.body, (r - 0.28, r + 0.28), y, (-0.02, 0.12), ochre);
        }
    }
    church_tower(&mut out, &paint);
    out.chimney = 30.3;
    out
}

/// Tower with a portal, bell openings, clocks and an onion dome.
fn church_tower(out: &mut HouseMesh, paint: &HousePaint) {
    let (white, ochre) = (paint.plaster, paint.trim);
    let stone = Vec3::new(0.50, 0.47, 0.43);
    let (tz, half, top) = (-12.0_f32, 2.5_f32, 19.6_f32);
    let ring =
        |y: f32, r: f32| [(-r, -r), (r, -r), (r, r), (-r, r)].map(|(x, z)| Vec3::new(x, y, tz + z));
    let m = &mut out.body;
    m.hexa(ring(-0.8, half + 0.12), ring(1.1, half + 0.12), stone);
    m.hexa(ring(1.1, half), ring(top, half), white);
    for (y, high) in [(11.8, 0.35), (top - 0.1, 0.5)] {
        m.hexa(ring(y, half + 0.28), ring(y + high, half + 0.28), ochre);
    }
    for (dir, right) in [
        (Vec3::NEG_Z, Vec3::NEG_X),
        (Vec3::Z, Vec3::X),
        (Vec3::NEG_X, Vec3::Z),
        (Vec3::X, Vec3::NEG_Z),
    ] {
        let w = Wall {
            foot: Vec3::Z * tz + dir * half,
            right,
            out: dir,
            width: 2.0 * half,
        };
        belfry(&mut out.body, &w, ochre);
        if dir == Vec3::NEG_Z {
            let wood = paint.timber;
            w.slab(&mut out.body, (-0.95, 0.95), (0.3, 3.0), (-0.02, 0.1), wood);
            for side in [-1.1_f32, 1.1] {
                w.slab(
                    &mut out.body,
                    (side - 0.16, side + 0.16),
                    (0.3, 3.0),
                    (0.0, 0.2),
                    ochre,
                );
            }
            w.slab(&mut out.body, (-1.4, 1.4), (3.0, 3.3), (0.0, 0.32), ochre);
            w.slab(&mut out.body, (-1.5, 1.5), (-0.3, 0.3), (0.0, 0.8), stone);
            tall_window(out, &w, 0.0, (5.2, 7.6), 0.42, ochre);
        }
    }
    // Onion dome, lantern, small onion, gilded ball and cross.
    let copper = Vec3::new(0.36, 0.55, 0.46);
    let gold = Vec3::new(0.85, 0.66, 0.25);
    let profile = [
        (20.0, 2.85),
        (20.4, 2.35),
        (20.9, 2.45),
        (21.7, 2.95),
        (22.6, 2.95),
        (23.4, 2.45),
        (24.1, 1.6),
        (24.7, 0.95),
        (25.2, 0.78),
        (26.3, 0.72),
        (26.45, 0.98),
        (27.0, 0.95),
        (27.6, 0.42),
        (28.6, 0.07),
    ];
    let dome: Vec<(Vec3, f32, Vec3)> = profile
        .iter()
        .enumerate()
        .map(|(k, &(y, r))| {
            let tone = if (8..10).contains(&k) { white } else { copper };
            (Vec3::new(0.0, y, tz), r, tone)
        })
        .collect();
    let m = &mut out.body;
    m.tube(&dome, 16);
    let at = |y: f32| Vec3::new(0.0, y, tz);
    m.tube(
        &[
            (at(28.45), 0.02, gold),
            (at(28.7), 0.24, gold),
            (at(28.95), 0.02, gold),
        ],
        8,
    );
    let cross = |y: (f32, f32), x: f32| {
        [y.0, y.1].map(|y| {
            [(-x, -0.05), (x, -0.05), (x, 0.05), (-x, 0.05)].map(|(x, z)| Vec3::new(x, y, tz + z))
        })
    };
    for [a, b] in [cross((28.9, 30.3), 0.05), cross((29.7, 29.82), 0.38)] {
        m.hexa(a, b, gold);
    }
}

/// A tall church window with a pointed top, lit from inside at night.
fn tall_window(
    out: &mut HouseMesh,
    wall: &Wall,
    r: f32,
    (y0, y1): (f32, f32),
    hw: f32,
    trim: Vec3,
) {
    let spring = y1 - hw * 1.3;
    for (m, grow, n, c) in [
        (&mut out.body, 0.16, 0.03, trim),
        (&mut out.lit, 0.0, 0.06, Vec3::ONE),
    ] {
        let (a, b) = (r - hw - grow, r + hw + grow);
        wall.pane(m, (a, b), (y0 - grow, spring), n, c);
        let mut tri = [
            wall.at(a, spring, n),
            wall.at(b, spring, n),
            wall.at(r, y1 + grow * 1.4, n),
        ];
        if (tri[1] - tri[0]).cross(tri[2] - tri[0]).dot(wall.out) < 0.0 {
            tri.swap(0, 1);
        }
        m.tri(tri, c);
    }
    wall.pane(
        &mut out.body,
        (r - 0.04, r + 0.04),
        (y0, y1 - 0.1),
        0.08,
        trim * 0.6,
    );
    for k in 1..4 {
        let y = y0 + (spring - y0) * fi(k) / 3.5;
        wall.pane(
            &mut out.body,
            (r - hw, r + hw),
            (y, y + 0.06),
            0.08,
            trim * 0.6,
        );
    }
}

/// Clock face over a louvred bell opening.
fn belfry(m: &mut MeshData, wall: &Wall, trim: Vec3) {
    let dark = Vec3::new(0.20, 0.17, 0.14);
    wall.slab(m, (-0.85, 0.85), (12.9, 15.5), (-0.02, 0.08), trim);
    wall.pane(m, (-0.68, 0.68), (13.05, 15.35), 0.10, dark);
    for k in 0..6 {
        let y = 13.15 + 0.38 * fi(k);
        wall.slab(m, (-0.68, 0.68), (y, y + 0.12), (0.08, 0.2), dark * 1.6);
    }
    let middle = 17.6;
    for (radius, n, c) in [
        (1.18, 0.06, trim),
        (1.02, 0.09, Vec3::new(0.94, 0.93, 0.89)),
    ] {
        for k in 0..20 {
            let spoke = |i: usize| {
                let a = TAU * fi(i) / 20.0;
                wall.at(radius * a.cos(), middle + radius * a.sin(), n)
            };
            let hub = wall.at(0.0, middle, n);
            let (a, b) = (spoke(k), spoke(k + 1));
            if (a - hub).cross(b - hub).dot(wall.out) > 0.0 {
                m.tri([hub, a, b], c);
            } else {
                m.tri([hub, b, a], c);
            }
        }
    }
    // Ten past ten, the time on every clock in a shop window.
    let ink = Vec3::new(0.10, 0.10, 0.11);
    for (angle, long, wide) in [(-1.0_f32, 0.62, 0.06), (1.05, 0.88, 0.045)] {
        let tip = (long * angle.sin(), long * angle.cos());
        let across = (wide * angle.cos(), -wide * angle.sin());
        let q = [
            wall.at(-across.0, middle - across.1, 0.12),
            wall.at(across.0, middle + across.1, 0.12),
            wall.at(
                tip.0 + across.0 * 0.5,
                middle + tip.1 + across.1 * 0.5,
                0.12,
            ),
            wall.at(
                tip.0 - across.0 * 0.5,
                middle + tip.1 - across.1 * 0.5,
                0.12,
            ),
        ];
        m.quad_facing(q, wall.out, ink);
    }
}

// ---------------------------------------------------------------------------------------
// Stone arch bridge
// ---------------------------------------------------------------------------------------

/// The bridge in its own frame: u along the road, y up (world height), v across.
#[derive(Debug, Clone, PartialEq)]
pub struct BridgeSpec {
    /// Road surface height at even steps of u from `-half_length` to `half_length`.
    pub deck: Vec<f32>,
    /// Half the length of the masonry.
    pub half_length: f32,
    /// Half the width of the opening.
    pub half_span: f32,
    /// Where the arch springs from the abutments.
    pub spring: f32,
    /// Lowest masonry, below any ground or river bed.
    pub foot: f32,
    /// Half the clear width between the parapets.
    pub half_road: f32,
    /// Stone tones.
    pub seed: u32,
}

/// Stone above the crown of the arch, road included.
pub const CROWN: f32 = 0.75;
/// Thickness of a parapet.
pub const PARAPET: f32 = 0.42;
const PARAPET_HIGH: f32 = 0.95;
const RING: f32 = 0.55;

impl BridgeSpec {
    /// Road surface height at `u`.
    #[must_use]
    pub fn deck_at(&self, u: f32) -> f32 {
        let last = self.deck.len().saturating_sub(1);
        let f = ((u + self.half_length) / (2.0 * self.half_length)).clamp(0.0, 1.0) * fi(last);
        let mut k = 0_usize;
        while k + 1 < last && fi(k + 1) <= f {
            k += 1;
        }
        let at = |i: usize| self.deck.get(i).copied().unwrap_or(0.0);
        at(k) + (at((k + 1).min(last)) - at(k)) * (f - fi(k)).clamp(0.0, 1.0)
    }

    /// Height of the arch above its springing.
    #[must_use]
    pub fn rise(&self) -> f32 {
        self.deck_at(0.0) - CROWN - self.spring
    }

    /// Underside of the arch at `u`, or `None` where there is solid masonry.
    #[must_use]
    pub fn soffit(&self, u: f32) -> Option<f32> {
        let t = u / self.half_span;
        (t.abs() < 1.0).then(|| self.spring + self.rise() * (1.0 - t * t).sqrt())
    }
}

/// Build the bridge: spandrel walls in coursed stone, a ring of voussoirs, the vault,
/// parapets with a coping. The road surface itself belongs to the road mesh.
#[must_use]
pub fn stone_bridge(spec: &BridgeSpec) -> MeshData {
    let mut m = MeshData::default();
    let mut rng = Lcg(spec.seed.wrapping_mul(4241).wrapping_add(9));
    rng.unit();
    let stone = Vec3::new(0.60, 0.56, 0.485);
    let outer = spec.half_road + PARAPET;
    let tones: Vec<f32> = (0..257).map(|_| rng.range(0.90, 1.07)).collect();
    for side in [-1.0_f32, 1.0] {
        spandrel(&mut m, spec, side * outer, stone, &tones);
        voussoirs(&mut m, spec, side, outer, stone);
        parapet(&mut m, spec, side, stone);
    }
    let vault = 28_usize;
    let edge = |k: usize| {
        let a = PI * fi(k) / fi(vault);
        (
            -spec.half_span * a.cos(),
            spec.spring + spec.rise() * a.sin(),
        )
    };
    for k in 0..vault {
        let ((u0, y0), (u1, y1)) = (edge(k), edge(k + 1));
        let mid = Vec3::new(f32::midpoint(u0, u1), f32::midpoint(y0, y1), 0.0);
        let q = [
            Vec3::new(u0, y0, -outer),
            Vec3::new(u1, y1, -outer),
            Vec3::new(u1, y1, outer),
            Vec3::new(u0, y0, outer),
        ];
        let tone = tones[k % tones.len()];
        m.quad_facing(
            q,
            Vec3::new(0.0, spec.spring - 1.0, 0.0) - mid,
            stone * 0.82 * tone,
        );
    }
    // Abutment faces below the springing, and the two ends in the banks.
    for side in [-1.0_f32, 1.0] {
        for (u, top, face) in [
            (side * spec.half_span, spec.spring, -side),
            (
                side * spec.half_length,
                spec.deck_at(side * spec.half_length) - 0.04,
                side,
            ),
        ] {
            let q = [
                Vec3::new(u, spec.foot, -outer),
                Vec3::new(u, spec.foot, outer),
                Vec3::new(u, top, outer),
                Vec3::new(u, top, -outer),
            ];
            m.quad_facing(q, Vec3::X * face, stone * 0.85);
        }
    }
    m
}

/// One side wall in running bond, cut to the arch below and the road above.
fn spandrel(m: &mut MeshData, spec: &BridgeSpec, v: f32, stone: Vec3, tones: &[f32]) {
    let (course, step) = (0.46_f32, 0.5_f32);
    let out = Vec3::Z * v.signum();
    let bottom = |u: f32| spec.soffit(u).unwrap_or(spec.foot);
    let top = |u: f32| spec.deck_at(u) - 0.04;
    // Column edges on an even grid, plus the two springing lines.
    let mut edges = vec![-spec.half_length];
    let mut k = 1_usize;
    while -spec.half_length + step * fi(k) < spec.half_length - 1e-3 {
        edges.push(-spec.half_length + step * fi(k));
        k += 1;
    }
    edges.push(spec.half_length);
    edges.extend_from_slice(&[-spec.half_span, spec.half_span]);
    // Finer where the arch is steep.
    for f in [0.996, 0.985, 0.965, 0.93] {
        edges.extend_from_slice(&[-spec.half_span * f, spec.half_span * f]);
    }
    edges.sort_by(f32::total_cmp);
    edges.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    for pair in edges.windows(2) {
        let (u0, u1) = (pair[0], pair[1]);
        let mid = f32::midpoint(u0, u1);
        // Limits taken just inside the column, so the jump at the springing stays sharp.
        let (e0, e1) = (u0 + (u1 - u0) * 1e-3, u1 - (u1 - u0) * 1e-3);
        let (l0, l1, h0, h1) = (bottom(e0), bottom(e1), top(u0), top(u1));
        let mut row = 0_usize;
        loop {
            let (y0, y1) = (
                spec.foot + course * fi(row),
                spec.foot + course * fi(row + 1),
            );
            if y0 > h0.max(h1) {
                break;
            }
            let shift = if row.is_multiple_of(2) { 0.0 } else { 0.5 };
            let mut brick = 0_usize;
            while fi(brick + 1) - shift < (mid + spec.half_length) / 1.05 {
                brick += 1;
            }
            let tone = tones[(brick * 31 + row * 87) % tones.len()];
            let q = [
                Vec3::new(u0, y0.clamp(l0, h0.max(l0)), v),
                Vec3::new(u1, y0.clamp(l1, h1.max(l1)), v),
                Vec3::new(u1, y1.clamp(l1, h1.max(l1)), v),
                Vec3::new(u0, y1.clamp(l0, h0.max(l0)), v),
            ];
            m.quad_facing(q, out, stone * tone);
            row += 1;
        }
    }
}

/// The ring of wedge stones, a little proud of the wall.
fn voussoirs(m: &mut MeshData, spec: &BridgeSpec, side: f32, outer: f32, stone: Vec3) {
    let count = 23_usize;
    let (a, b) = (spec.half_span, spec.rise());
    let on = |t: f32, grow: f32| {
        let p = Vec3::new(-a * t.cos(), spec.spring + b * t.sin(), 0.0);
        let n = Vec3::new(-t.cos() / a, t.sin() / b, 0.0).normalize_or_zero();
        p + n * grow
    };
    for k in 0..count {
        let (t0, t1) = (
            PI * fi(k) / fi(count) + 0.006,
            PI * fi(k + 1) / fi(count) - 0.006,
        );
        let key = k == count / 2;
        let long = if key { RING + 0.14 } else { RING };
        let tone = if key {
            1.12
        } else if k % 2 == 0 {
            1.06
        } else {
            0.97
        };
        let ring = |v: f32| {
            [on(t0, -0.02), on(t1, -0.02), on(t1, long), on(t0, long)].map(|p| p + Vec3::Z * v)
        };
        let proud = if key { 0.16 } else { 0.09 };
        m.hexa(
            ring(side * (outer - 0.1)),
            ring(side * (outer + proud)),
            stone * tone,
        );
    }
}

/// Parapet wall, coping stones and a string course at road level.
fn parapet(m: &mut MeshData, spec: &BridgeSpec, side: f32, stone: Vec3) {
    let count = 2 * spec.deck.len().saturating_sub(1).max(1) / 2;
    let step = 2.0 * spec.half_length / fi(count);
    let mut run = |u0: f32, u1: f32, v: (f32, f32), y: (f32, f32), color: Vec3| {
        let ring = |lift: f32| {
            [(u0, v.0), (u1, v.0), (u1, v.1), (u0, v.1)]
                .map(|(u, w)| Vec3::new(u, spec.deck_at(u) + lift, side * w))
        };
        m.hexa(ring(y.0), ring(y.1), color);
    };
    let (inner, outer) = (spec.half_road, spec.half_road + PARAPET);
    for k in 0..count {
        let u0 = -spec.half_length + step * fi(k);
        let u1 = u0 + step;
        let tone = [1.0, 0.95, 1.03][k % 3];
        run(
            u0,
            u1,
            (inner, outer),
            (-0.3, PARAPET_HIGH - 0.14),
            stone * tone,
        );
        run(
            u0 + 0.01,
            u1 - 0.01,
            (inner - 0.07, outer + 0.07),
            (PARAPET_HIGH - 0.14, PARAPET_HIGH),
            stone * 1.13 * tone,
        );
        run(
            u0,
            u1,
            (outer - 0.02, outer + 0.10),
            (-0.22, -0.04),
            stone * 1.08,
        );
    }
    // End posts.
    for end in [-1.0_f32, 1.0] {
        let (a, b) = (
            end * (spec.half_length - 0.45),
            end * (spec.half_length + 0.25),
        );
        run(
            a.min(b),
            a.max(b),
            (inner - 0.12, outer + 0.14),
            (-1.2, PARAPET_HIGH + 0.22),
            stone * 1.05,
        );
        run(
            a.min(b) - 0.06,
            a.max(b) + 0.06,
            (inner - 0.2, outer + 0.22),
            (PARAPET_HIGH + 0.22, PARAPET_HIGH + 0.38),
            stone * 1.16,
        );
    }
}

// ---------------------------------------------------------------------------------------
// Road
// ---------------------------------------------------------------------------------------

/// One cross-section of a road: surface centre, level unit vector to the right-hand
/// side, half the asphalt, and the shoulder beyond it (0 on the bridge).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadSection {
    /// Surface centre.
    pub at: Vec3,
    /// Level, to the right.
    pub side: Vec3,
    /// Half the asphalt.
    pub half: f32,
    /// Gravel or pavement beyond the asphalt.
    pub shoulder: f32,
    /// Paint a centre dash from this section to the next.
    pub dash: bool,
}

/// Asphalt, shoulders with a small kerb that reaches into the ground, and centre dashes.
#[must_use]
pub fn road_surface(sections: &[RoadSection], seed: u32) -> MeshData {
    let mut m = MeshData::default();
    let mut rng = Lcg(seed);
    let asphalt = Vec3::new(0.265, 0.265, 0.275);
    let gravel = Vec3::new(0.52, 0.49, 0.43);
    let paint = Vec3::new(0.80, 0.79, 0.74);
    let point = |s: &RoadSection, v: f32, drop: f32| s.at + s.side * v - Vec3::Y * drop;
    for pair in sections.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let mut strip = |va: (f32, f32), vb: (f32, f32), da: (f32, f32), out: Vec3, c: Vec3| {
            let q = [
                point(a, va.0, da.0),
                point(b, vb.0, da.0),
                point(b, vb.1, da.1),
                point(a, va.1, da.1),
            ];
            m.quad_facing(q, out, c);
        };
        let tone = asphalt * rng.range(0.96, 1.04);
        strip((-a.half, 0.0), (-b.half, 0.0), (0.02, 0.0), Vec3::Y, tone);
        strip((0.0, a.half), (0.0, b.half), (0.0, 0.02), Vec3::Y, tone);
        if a.dash {
            strip(
                (-0.07, 0.07),
                (-0.07, 0.07),
                (-0.015, -0.015),
                Vec3::Y,
                paint,
            );
        }
        let grit = gravel * rng.range(0.93, 1.06);
        for s in [-1.0_f32, 1.0] {
            let (ea, eb) = (s * (a.half + a.shoulder), s * (b.half + b.shoulder));
            if a.shoulder + b.shoulder > 0.01 {
                strip(
                    (s * a.half, ea),
                    (s * b.half, eb),
                    (0.02, 0.05),
                    Vec3::Y,
                    grit,
                );
            }
            strip((ea, ea), (eb, eb), (0.05, 0.45), a.side * s, grit * 0.8);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(p: [f32; 3]) -> Vec3 {
        Vec3::from_array(p)
    }

    /// Finite, indexed correctly, unit normals on the side the winding says, sane colours.
    fn sound(m: &MeshData, name: &str) {
        let n = m.positions.len();
        assert!(m.triangles() > 0, "{name}: empty");
        assert_eq!(n, m.normals.len(), "{name}");
        assert_eq!(n, m.colors.len(), "{name}");
        assert_eq!(m.indices.len() % 3, 0, "{name}");
        assert!(
            m.positions.iter().flatten().all(|x| x.is_finite()),
            "{name}"
        );
        assert!(
            m.colors.iter().flatten().all(|c| (0.0..=1.0).contains(c)),
            "{name}: colour out of range"
        );
        for t in m.indices.chunks(3) {
            let id: Vec<usize> = t.iter().filter_map(|&i| usize::try_from(i).ok()).collect();
            assert!(id.len() == 3 && id.iter().all(|&i| i < n), "{name}: index");
            let p = [0, 1, 2].map(|k| v(m.positions[id[k]]));
            let face = (p[1] - p[0]).cross(p[2] - p[0]);
            assert!(face.length() > 1e-6, "{name}: sliver");
            for &i in &id {
                let normal = v(m.normals[i]);
                assert!(
                    (normal.length() - 1.0).abs() < 1e-3,
                    "{name}: normal length"
                );
                assert!(normal.dot(face) > 0.0, "{name}: normal against the winding");
            }
        }
    }

    fn houses() -> Vec<HouseSpec> {
        (0..40_u8)
            .map(|k| HouseSpec {
                width: 7.0 + 0.4 * f32::from(k % 9),
                depth: 7.2 + 0.3 * f32::from(k % 7),
                floors: 1 + k % 2,
                gable_front: k % 4 > 1,
                seed: u32::from(k) * 131,
            })
            .collect()
    }

    fn bridge() -> BridgeSpec {
        BridgeSpec {
            deck: vec![1.5, 2.0, 2.5, 2.75, 2.5, 2.0, 1.5],
            half_length: 12.0,
            half_span: 7.5,
            spring: -0.6,
            foot: -3.0,
            half_road: 3.0,
            seed: 3,
        }
    }

    #[test]
    fn the_same_seed_builds_the_same_mesh() {
        for s in Species::ALL {
            assert_eq!(tree(s, 3), tree(s, 3));
            assert_ne!(tree(s, 3), tree(s, 4), "{s:?} ignores its seed");
        }
        for h in houses() {
            assert_eq!(house(&h), house(&h));
        }
        assert_eq!(stone_bridge(&bridge()), stone_bridge(&bridge()));
        assert_eq!(church(), church());
    }

    #[test]
    fn every_mesh_is_sound() {
        for s in Species::ALL {
            for k in 0..12 {
                sound(&tree(s, k), &format!("{s:?} {k}"));
            }
        }
        for h in houses().into_iter().chain([HouseSpec {
            width: 34.0,
            depth: 8.0,
            floors: 2,
            gable_front: false,
            seed: 1,
        }]) {
            let built = house(&h);
            sound(&built.body, "house");
            sound(&built.lit, "lit panes");
            if built.dark.triangles() > 0 {
                sound(&built.dark, "dark panes");
            }
        }
        sound(&stone_bridge(&bridge()), "bridge");
        sound(&vine(1), "vine");
        sound(&church().body, "church");
        sound(&church().lit, "church windows");
    }

    #[test]
    fn trees_stay_in_budget_and_in_reach() {
        for s in Species::ALL {
            for k in 0..s.variants() {
                let m = tree(s, u32::try_from(k).unwrap_or(0));
                assert!(m.triangles() <= s.budget(), "{s:?} {k}: {}", m.triangles());
                let widest = m
                    .positions
                    .iter()
                    .map(|p| p[0].hypot(p[2]))
                    .fold(0.0, f32::max);
                assert!(widest <= s.reach(), "{s:?} {k} reaches {widest}");
                let (lo, hi) = m.bounds();
                assert!(lo.y < 0.0, "{s:?} {k} floats");
                assert!(s == Species::Bush || hi.y > 7.0, "{s:?} {k}: {}", hi.y);
            }
        }
    }

    #[test]
    fn species_have_their_own_shape() {
        for k in 0..4 {
            let share = |s: Species| {
                let (lo, hi) = tree(s, k).bounds();
                (hi.x - lo.x) / hi.y
            };
            assert!(share(Species::Spruce) < 0.55, "a spruce is slim");
            assert!(share(Species::Broadleaf) > share(Species::Spruce));
            assert!(share(Species::Broadleaf) > share(Species::Birch));
        }
        // A spruce narrows towards the top: compare the lower and the upper half.
        let m = tree(Species::Spruce, 1);
        let top = m.bounds().1.y;
        let widest = |a: f32, b: f32| {
            m.positions
                .iter()
                .filter(|p| p[1] > a * top && p[1] < b * top)
                .map(|p| p[0].hypot(p[2]))
                .fold(0.0, f32::max)
        };
        assert!(widest(0.75, 1.0) < 0.5 * widest(0.05, 0.4));
    }

    #[test]
    fn houses_have_a_chimney_above_the_ridge_and_a_roof_beyond_the_walls() {
        for spec in houses() {
            let h = house(&spec);
            assert!(h.body.triangles() < 5200, "{}", h.body.triangles());
            let (lo, hi) = h.body.bounds();
            assert!(
                (hi.y - h.chimney).abs() < 1e-3,
                "something tops the chimney"
            );
            assert!(h.chimney > h.ridge + 0.5, "{} {}", h.chimney, h.ridge);
            assert!(hi.x > spec.width / 2.0 + 0.4 && lo.x < -spec.width / 2.0 - 0.4);
            assert!(hi.z > spec.depth / 2.0 + 0.4);
            let front = -spec.depth / 2.0 - lo.z;
            assert!(front <= HOUSE_FRONT + 0.05, "front reaches out {front}");
            assert!(lo.y < -0.5, "no foundation");
        }
    }

    #[test]
    fn the_arch_is_open_and_the_road_lies_on_top() {
        let spec = bridge();
        let m = stone_bridge(&spec);
        assert!(m.triangles() < 7000, "{}", m.triangles());
        // Nothing of the bridge crosses the opening: shoot a ray through it at each of
        // these points, along v, and count the faces it meets.
        for (u, y) in [
            (0.0, 0.0),
            (0.0, 1.2),
            (4.5, 0.3),
            (-6.5, -0.2),
            (0.0, -2.0),
        ] {
            let hits = m
                .indices
                .chunks(3)
                .filter(|t| {
                    let p: Vec<Vec3> = t
                        .iter()
                        .filter_map(|&i| usize::try_from(i).ok())
                        .map(|i| v(m.positions[i]))
                        .collect();
                    let edge = |a: Vec3, b: Vec3| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (u - a.x);
                    let (a, b, c) = (edge(p[0], p[1]), edge(p[1], p[2]), edge(p[2], p[0]));
                    (a > 0.0 && b > 0.0 && c > 0.0) || (a < 0.0 && b < 0.0 && c < 0.0)
                })
                .count();
            assert_eq!(hits, 0, "stone in the opening at ({u}, {y})");
        }
        // But there is stone beside and above it.
        assert!(spec.soffit(7.6).is_none());
        for k in -7..=7_i8 {
            let u = f32::from(k);
            let roof = spec.soffit(u).unwrap_or(f32::INFINITY);
            assert!(roof + 0.5 < spec.deck_at(u), "thin crown at {u}");
        }
    }
}
