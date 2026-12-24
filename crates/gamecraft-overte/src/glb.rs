//! A small binary glTF writer: boxes, cylinders and spheres with plain PBR materials,
//! merged into one mesh with one primitive per material. No textures, no animation.

// positions, normals, indices, sines: the usual one-letter names of mesh code
#![allow(clippy::many_single_char_names)]

use glam::{Mat3, Mat4, Vec3};
use serde_json::json;
use std::f32::consts::{PI, TAU};

/// The primitive shapes, all of unit size and centred on the origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Cube with edge 1.
    Cube,
    /// Cylinder of diameter 1 and height 1, axis +Y.
    Cylinder,
    /// Sphere of diameter 1.
    Sphere,
}

/// Surfaces of the clock tower.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// Light landing stone.
    Stone,
    /// Dark stone.
    Dark,
    /// Shaft wall.
    Wall,
    /// Brass machinery.
    Brass,
    /// Gilded rims and stairs.
    Gold,
    /// Black iron.
    Iron,
    /// Lamp light.
    Glow,
    /// Moonlit window.
    Moon,
}

impl Paint {
    const ALL: [Self; 8] = [
        Self::Stone,
        Self::Dark,
        Self::Wall,
        Self::Brass,
        Self::Gold,
        Self::Iron,
        Self::Glow,
        Self::Moon,
    ];

    /// (linear base colour, metallic, roughness, emissive).
    fn surface(self) -> ([f32; 3], f32, f32, [f32; 3]) {
        const OFF: [f32; 3] = [0.0; 3];
        match self {
            Self::Stone => ([0.30, 0.25, 0.20], 0.0, 0.85, OFF),
            Self::Dark => ([0.10, 0.085, 0.09], 0.0, 0.95, OFF),
            Self::Wall => ([0.075, 0.062, 0.075], 0.0, 0.95, OFF),
            Self::Brass => ([0.72, 0.42, 0.12], 0.65, 0.38, [0.03, 0.017, 0.004]),
            Self::Gold => ([1.0, 0.68, 0.20], 0.65, 0.30, [0.06, 0.038, 0.01]),
            Self::Iron => ([0.03, 0.028, 0.03], 0.8, 0.5, OFF),
            Self::Glow => ([1.0, 0.64, 0.17], 0.0, 0.4, [1.0, 0.7, 0.28]),
            Self::Moon => ([0.32, 0.45, 1.0], 0.0, 0.5, [0.32, 0.45, 0.95]),
        }
    }
}

/// One painted shape, placed in the model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// Which primitive.
    pub shape: Shape,
    /// Its surface.
    pub paint: Paint,
    /// Where it is, in metres.
    pub place: Mat4,
}

/// A finished model file and the box around it. Overte sizes a model by its box, so the
/// client needs both.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// The `.glb` file.
    pub bytes: Vec<u8>,
    /// Centre of the bounding box, metres.
    pub centre: Vec3,
    /// Size of the bounding box, metres.
    pub size: Vec3,
}

/// Vertices of one primitive shape: positions, normals, triangle indices.
type Soup = (Vec<Vec3>, Vec<Vec3>, Vec<u32>);

fn index(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn real(n: u16) -> f32 {
    f32::from(n)
}

fn cube() -> Soup {
    let (mut p, mut n, mut i) = (Vec::new(), Vec::new(), Vec::new());
    for normal in [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ] {
        let u = if normal.y.abs() > 0.5 {
            Vec3::X
        } else {
            Vec3::Y
        };
        let v = normal.cross(u);
        let first = index(p.len());
        for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            p.push(normal * 0.5 + u * a + v * b);
            n.push(normal);
        }
        i.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    (p, n, i)
}

fn cylinder() -> Soup {
    const SIDES: u16 = 28;
    let (mut p, mut n, mut i) = (Vec::new(), Vec::new(), Vec::new());
    for k in 0..=SIDES {
        let (s, c) = (real(k) / real(SIDES) * TAU).sin_cos();
        for y in [-0.5, 0.5] {
            p.push(Vec3::new(c * 0.5, y, s * 0.5));
            n.push(Vec3::new(c, 0.0, s));
        }
    }
    for k in 0..u32::from(SIDES) {
        let a = k * 2;
        i.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
    }
    for y in [-0.5_f32, 0.5] {
        let normal = Vec3::Y * y.signum();
        let hub = index(p.len());
        p.push(Vec3::Y * y);
        n.push(normal);
        for k in 0..=SIDES {
            let (s, c) = (real(k) / real(SIDES) * TAU).sin_cos();
            p.push(Vec3::new(c * 0.5, y, s * 0.5));
            n.push(normal);
        }
        for k in 1..=u32::from(SIDES) {
            if y > 0.0 {
                i.extend([hub, hub + k + 1, hub + k]);
            } else {
                i.extend([hub, hub + k, hub + k + 1]);
            }
        }
    }
    (p, n, i)
}

fn sphere() -> Soup {
    const RINGS: u16 = 12;
    const SIDES: u16 = 20;
    let (mut p, mut n, mut i) = (Vec::new(), Vec::new(), Vec::new());
    for r in 0..=RINGS {
        let (rs, rc) = (real(r) / real(RINGS) * PI).sin_cos();
        for k in 0..=SIDES {
            let (s, c) = (real(k) / real(SIDES) * TAU).sin_cos();
            let d = Vec3::new(rs * c, rc, rs * s);
            p.push(d * 0.5);
            n.push(d);
        }
    }
    let row = u32::from(SIDES) + 1;
    for r in 0..u32::from(RINGS) {
        for k in 0..u32::from(SIDES) {
            let a = r * row + k;
            i.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
        }
    }
    (p, n, i)
}

fn soup(shape: Shape) -> Soup {
    match shape {
        Shape::Cube => cube(),
        Shape::Cylinder => cylinder(),
        Shape::Sphere => sphere(),
    }
}

/// Append values to the buffer and return their view's JSON.
fn view(bin: &mut Vec<u8>, bytes: &[u8], target: u32) -> serde_json::Value {
    let start = bin.len();
    bin.extend_from_slice(bytes);
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    json!({ "buffer": 0, "byteOffset": start, "byteLength": bytes.len(), "target": target })
}

fn floats(v: &[Vec3]) -> Vec<u8> {
    v.iter()
        .flat_map(Vec3::to_array)
        .flat_map(f32::to_le_bytes)
        .collect()
}

/// Merge the pieces into one model. `None` if there are none.
#[must_use]
pub fn build(name: &str, pieces: &[Piece]) -> Option<Model> {
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    let mut bin = Vec::new();
    let (mut views, mut accessors, mut primitives, mut materials) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for paint in Paint::ALL {
        let (mut p, mut n, mut i) = (Vec::new(), Vec::new(), Vec::<u32>::new());
        for piece in pieces.iter().filter(|q| q.paint == paint) {
            let (sp, sn, si) = soup(piece.shape);
            let first = index(p.len());
            let turn = Mat3::from_mat4(piece.place).inverse().transpose();
            p.extend(sp.iter().map(|v| piece.place.transform_point3(*v)));
            n.extend(sn.iter().map(|v| (turn * *v).normalize_or(Vec3::Y)));
            i.extend(si.iter().map(|k| first + k));
        }
        if p.is_empty() {
            continue;
        }
        let plo = p.iter().copied().fold(Vec3::splat(f32::MAX), Vec3::min);
        let phi = p.iter().copied().fold(Vec3::splat(f32::MIN), Vec3::max);
        lo = lo.min(plo);
        hi = hi.max(phi);
        let at = views.len();
        views.push(view(&mut bin, &floats(&p), 34962));
        views.push(view(&mut bin, &floats(&n), 34962));
        let raw: Vec<u8> = i.iter().flat_map(|k| k.to_le_bytes()).collect();
        views.push(view(&mut bin, &raw, 34963));
        accessors.push(
            json!({ "bufferView": at, "componentType": 5126, "count": p.len(),
            "type": "VEC3", "min": plo.to_array(), "max": phi.to_array() }),
        );
        accessors.push(
            json!({ "bufferView": at + 1, "componentType": 5126, "count": n.len(),
            "type": "VEC3" }),
        );
        accessors.push(
            json!({ "bufferView": at + 2, "componentType": 5125, "count": i.len(),
            "type": "SCALAR" }),
        );
        primitives.push(json!({ "attributes": { "POSITION": at, "NORMAL": at + 1 },
            "indices": at + 2, "material": materials.len(), "mode": 4 }));
        let (c, metal, rough, glow) = paint.surface();
        materials.push(json!({
            "name": format!("{paint:?}"),
            "pbrMetallicRoughness": { "baseColorFactor": [c[0], c[1], c[2], 1.0],
                "metallicFactor": metal, "roughnessFactor": rough },
            "emissiveFactor": glow,
        }));
    }
    if primitives.is_empty() {
        return None;
    }
    let doc = json!({
        "asset": { "version": "2.0", "generator": "GameCraft" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "name": name, "mesh": 0 }],
        "meshes": [{ "name": name, "primitives": primitives }],
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{ "byteLength": bin.len() }],
    });
    let mut head = doc.to_string().into_bytes();
    while !head.len().is_multiple_of(4) {
        head.push(b' ');
    }
    let mut bytes = Vec::with_capacity(28 + head.len() + bin.len());
    bytes.extend_from_slice(b"glTF");
    bytes.extend_from_slice(&2_u32.to_le_bytes());
    bytes.extend_from_slice(&index(28 + head.len() + bin.len()).to_le_bytes());
    bytes.extend_from_slice(&index(head.len()).to_le_bytes());
    bytes.extend_from_slice(b"JSON");
    bytes.extend_from_slice(&head);
    bytes.extend_from_slice(&index(bin.len()).to_le_bytes());
    bytes.extend_from_slice(b"BIN\0");
    bytes.extend_from_slice(&bin);
    Some(Model {
        bytes,
        centre: (lo + hi) * 0.5,
        size: hi - lo,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_point_outwards() {
        for shape in [Shape::Cube, Shape::Cylinder, Shape::Sphere] {
            let (p, n, i) = soup(shape);
            assert_eq!(p.len(), n.len());
            for t in i.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|k| p[k as usize]);
                let face = (b - a).cross(c - a);
                if face.length() > 1e-6 {
                    assert!(face.dot(a + b + c) > 0.0, "{shape:?} face is inside out");
                }
            }
        }
    }

    #[test]
    fn a_model_is_a_well_formed_glb_with_its_box() {
        let piece = |paint, x| Piece {
            shape: Shape::Cube,
            paint,
            place: Mat4::from_translation(Vec3::X * x) * Mat4::from_scale(Vec3::new(2.0, 1.0, 1.0)),
        };
        let model = build("m", &[piece(Paint::Brass, 0.0), piece(Paint::Iron, 3.0)]);
        assert!(model.is_some());
        if let Some(m) = model {
            assert_eq!(&m.bytes[..4], b"glTF");
            let word = |at: usize| {
                usize::try_from(u32::from_le_bytes([
                    m.bytes[at],
                    m.bytes[at + 1],
                    m.bytes[at + 2],
                    m.bytes[at + 3],
                ]))
                .unwrap_or(0)
            };
            assert_eq!(word(8), m.bytes.len());
            let json: serde_json::Value =
                serde_json::from_slice(&m.bytes[20..20 + word(12)]).unwrap_or_default();
            assert_eq!(json["materials"].as_array().map_or(0, Vec::len), 2);
            assert_eq!(
                json["buffers"][0]["byteLength"].as_u64(),
                u64::try_from(word(20 + word(12))).ok()
            );
            assert!((m.size - Vec3::new(5.0, 1.0, 1.0)).length() < 1e-5);
            assert!((m.centre - Vec3::new(1.5, 0.0, 0.0)).length() < 1e-5);
        }
        assert!(build("none", &[]).is_none());
    }
}
