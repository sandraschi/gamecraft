//! Snowman figures for the depot's runners and platformers, replacing the single
//! blob: three stacked snowballs, coal eyes and buttons, a carrot nose, twig arms
//! with mittens, a scarf and a tilted top hat whose band and the scarf carry the
//! game's accent colour. Built from Godot primitives so the forge stays asset-free.
//! Only the look changes: the collider stays the archetype's own capsule or box,
//! so physics and the verified traces are untouched.

use gamecraft_core::{NodeId, Transform};
use glam::{Quat, Vec3};

use crate::model::Forge;
use crate::render::Glyph;

const SNOW: [f32; 3] = [0.95, 0.97, 1.0];
const COAL: [f32; 3] = [0.07, 0.07, 0.09];
const CARROT: [f32; 3] = [1.0, 0.48, 0.1];
const TWIG: [f32; 3] = [0.42, 0.27, 0.13];

/// Snowballs as (node name, radius, centre height); the body is one unit tall,
/// centred on the node, so the feet sit at -0.5 like the old capsule's.
const BALLS: [(&str, f32, f32); 3] = [
    ("Base", 0.27, -0.23),
    ("Belly", 0.2, 0.12),
    ("Head", 0.145, 0.39),
];

/// What every part of one snowman needs: where to hang it, its materials and
/// which way it faces.
struct Kit {
    root: NodeId,
    snow: String,
    coal: String,
    carrot: String,
    twig: String,
    wool: String,
    /// The face looks at the camera (+z), turned into the run (+x).
    face: Vec3,
    /// Horizontal axis across the body, for eyes, arms and the hat's tilt.
    side: Vec3,
}

impl Kit {
    /// One primitive under `parent` at `position`, turned by `rotation`.
    #[allow(clippy::too_many_arguments)]
    fn part(
        forge: &mut Forge,
        parent: NodeId,
        name: &str,
        mesh: &str,
        material: &str,
        position: Vec3,
        rotation: Quat,
    ) -> Result<NodeId, String> {
        let id = forge
            .place(name, "MeshInstance3D", Some(parent), position.to_array())
            .map_err(|err| err.to_string())?;
        if rotation != Quat::IDENTITY {
            forge
                .set_transform(
                    id,
                    Transform {
                        position,
                        rotation,
                        ..Transform::identity()
                    },
                )
                .map_err(|err| err.to_string())?;
        }
        forge
            .set_prop(id, "mesh", Forge::sub_ref(mesh))
            .map_err(|err| err.to_string())?;
        forge
            .set_prop(id, "material_override", Forge::sub_ref(material))
            .map_err(|err| err.to_string())?;
        Ok(id)
    }

    /// The three snowballs.
    fn body(&self, forge: &mut Forge) -> Result<(), String> {
        for (name, radius, y) in BALLS {
            let mesh = forge.sphere_mesh(name, radius, radius * 2.0);
            Self::part(
                forge,
                self.root,
                name,
                mesh.as_str(),
                self.snow.as_str(),
                Vec3::new(0.0, y, 0.0),
                Quat::IDENTITY,
            )?;
        }
        Ok(())
    }

    /// Coal eyes, carrot nose and coal buttons down the front.
    fn features(&self, forge: &mut Forge) -> Result<(), String> {
        let (f, side) = (self.face, self.side);
        let (_, head_r, head_y) = BALLS[2];
        let head = Vec3::new(0.0, head_y, 0.0);
        for (name, s) in [("EyeL", -1.0_f32), ("EyeR", 1.0_f32)] {
            let dir = (f + side * (0.36 * s) + Vec3::Y * 0.3).normalize();
            let mesh = forge.sphere_mesh(name, 0.024, 0.048);
            Self::part(
                forge,
                self.root,
                name,
                mesh.as_str(),
                self.coal.as_str(),
                head + dir * head_r * 0.96,
                Quat::IDENTITY,
            )?;
        }
        // the nose is a cone whose axis points along the face
        let nose = forge.cylinder_mesh("nose", 0.0, 0.03, 0.16);
        Self::part(
            forge,
            self.root,
            "Nose",
            nose.as_str(),
            self.carrot.as_str(),
            head + f * (head_r + 0.06),
            Quat::from_rotation_arc(Vec3::Y, f),
        )?;
        let (_, belly_r, belly_y) = BALLS[1];
        let (_, base_r, base_y) = BALLS[0];
        let buttons = [
            (belly_y, belly_r, 0.35_f32),
            (belly_y, belly_r, -0.1),
            (base_y, base_r, 0.45),
        ];
        for (index, (centre, radius, lift)) in buttons.into_iter().enumerate() {
            let dir = (f * lift.cos() + Vec3::Y * lift.sin()).normalize();
            let name = format!("Button{index}");
            let mesh = forge.sphere_mesh(name.as_str(), 0.028, 0.056);
            Self::part(
                forge,
                self.root,
                name.as_str(),
                mesh.as_str(),
                self.coal.as_str(),
                Vec3::new(0.0, centre, 0.0) + dir * radius * 0.97,
                Quat::IDENTITY,
            )?;
        }
        Ok(())
    }

    /// A scarf round the neck with one end hanging down the front, and twig
    /// arms raised a little with mittens.
    fn scarf_and_arms(&self, forge: &mut Forge) -> Result<(), String> {
        let (f, side) = (self.face, self.side);
        let (_, belly_r, belly_y) = BALLS[1];
        let neck_y = belly_y + belly_r * 0.82;
        let ring = forge.torus_mesh("scarf", 0.1, 0.165);
        Self::part(
            forge,
            self.root,
            "Scarf",
            ring.as_str(),
            self.wool.as_str(),
            Vec3::new(0.0, neck_y, 0.0),
            Quat::IDENTITY,
        )?;
        let end = forge.box_mesh("scarf_end", [0.07, 0.2, 0.035]);
        Self::part(
            forge,
            self.root,
            "ScarfEnd",
            end.as_str(),
            self.wool.as_str(),
            Vec3::new(0.0, neck_y - 0.1, 0.0) + f * 0.17 + side * 0.05,
            Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + side * 0.25).normalize()),
        )?;
        for (name, s) in [("ArmL", -1.0_f32), ("ArmR", 1.0_f32)] {
            let dir = (side * s + Vec3::Y * 0.55).normalize();
            let shoulder = Vec3::new(0.0, belly_y + 0.04, 0.0) + side * (s * belly_r * 0.9);
            let stick = forge.cylinder_mesh(name, 0.012, 0.016, 0.3);
            Self::part(
                forge,
                self.root,
                name,
                stick.as_str(),
                self.twig.as_str(),
                shoulder + dir * 0.15,
                Quat::from_rotation_arc(Vec3::Y, dir),
            )?;
            let mitt_name = format!("{name}Mitten");
            let mitt = forge.sphere_mesh(mitt_name.as_str(), 0.045, 0.09);
            Self::part(
                forge,
                self.root,
                mitt_name.as_str(),
                mitt.as_str(),
                self.wool.as_str(),
                shoulder + dir * 0.31,
                Quat::IDENTITY,
            )?;
        }
        Ok(())
    }

    /// A top hat tilted back a little, with a band in the accent colour.
    fn hat(&self, forge: &mut Forge) -> Result<(), String> {
        let (_, head_r, head_y) = BALLS[2];
        let at = Vec3::new(0.0, head_y + head_r * 0.85, 0.0);
        let hat = forge
            .place("Hat", "Node3D", Some(self.root), at.to_array())
            .map_err(|err| err.to_string())?;
        forge
            .set_transform(
                hat,
                Transform {
                    position: at,
                    rotation: Quat::from_axis_angle(self.side, -0.18),
                    ..Transform::identity()
                },
            )
            .map_err(|err| err.to_string())?;
        let pieces = [
            ("Brim", 0.16, 0.16, 0.025, 0.0, false),
            ("Crown", 0.1, 0.105, 0.17, 0.095, false),
            ("Band", 0.108, 0.108, 0.035, 0.035, true),
        ];
        for (name, top, bottom, height, y, accent) in pieces {
            let mesh = forge.cylinder_mesh(name, top, bottom, height);
            let material = if accent { &self.wool } else { &self.coal };
            Self::part(
                forge,
                hat,
                name,
                mesh.as_str(),
                material.as_str(),
                Vec3::new(0.0, y, 0.0),
                Quat::IDENTITY,
            )?;
        }
        Ok(())
    }
}

/// Build a snowman as the visible body of `body` (a `Node3D` named `Mesh`, where
/// the blob's mesh used to be). `accent` colours the scarf, hat band and mittens.
///
/// # Errors
///
/// Returns the bus error when a node cannot be placed.
pub fn snowman(forge: &mut Forge, body: NodeId, accent: [f32; 3]) -> Result<NodeId, String> {
    let root = forge
        .place("Mesh", "Node3D", Some(body), [0.0, 0.0, 0.0])
        .map_err(|err| err.to_string())?;
    let face = Vec3::new(0.57, 0.0, 0.82).normalize();
    let kit = Kit {
        root,
        snow: forge.material("snow", SNOW[0], SNOW[1], SNOW[2]),
        coal: forge.material("coal", COAL[0], COAL[1], COAL[2]),
        carrot: forge.material("carrot", CARROT[0], CARROT[1], CARROT[2]),
        twig: forge.material("twig", TWIG[0], TWIG[1], TWIG[2]),
        wool: forge.material("scarf", accent[0], accent[1], accent[2]),
        face,
        side: Vec3::Y.cross(face).normalize(),
    };
    kit.body(forge)?;
    kit.features(forge)?;
    kit.scarf_and_arms(forge)?;
    kit.hat(forge)?;
    Ok(root)
}

/// The rasterizer's stand-in for a snowman whose collider centre is (x, y):
/// three snowballs, the scarf in the player colour and the hat, standing on the
/// same feet as the one-unit rectangle it replaces.
#[must_use]
pub fn glyphs(x: f32, y: f32) -> Vec<Glyph> {
    let feet = y - 0.5;
    let ball = |cy: f32, d: f32| Glyph {
        x,
        y: feet + cy,
        w: d,
        h: d,
        color: 7,
        circle: true,
    };
    let rect = |cy: f32, w: f32, h: f32, color: u8| Glyph {
        x,
        y: feet + cy,
        w,
        h,
        color,
        circle: false,
    };
    vec![
        ball(0.27, 0.54),
        ball(0.62, 0.4),
        ball(0.89, 0.29),
        rect(0.78, 0.34, 0.07, 2),
        rect(1.03, 0.32, 0.04, 11),
        rect(1.11, 0.2, 0.15, 11),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build() -> (bool, usize) {
        let mut forge = Forge::new();
        let Ok(root) = forge.place("Root", "Node3D", None, [0.0; 3]) else {
            return (false, 0);
        };
        let Ok(body) = forge.place("Player", "CharacterBody3D", Some(root), [0.0; 3]) else {
            return (false, 0);
        };
        let ok = snowman(&mut forge, body, [1.0, 0.2, 0.2]).is_ok();
        (ok, forge.log.len())
    }

    #[test]
    fn snowman_builds_and_is_deterministic() {
        let (ok, len) = build();
        assert!(ok);
        assert!(len > 20, "a snowman is many parts, got {len} commands");
        assert_eq!(build().1, len);
    }

    #[test]
    fn glyphs_stand_on_the_feet() {
        let g = glyphs(3.0, 1.0);
        let bottom = g.iter().map(|g| g.y - g.h * 0.5).fold(f32::MAX, f32::min);
        let top = g.iter().map(|g| g.y + g.h * 0.5).fold(f32::MIN, f32::max);
        assert!((bottom - 0.5).abs() < 0.01, "feet at {bottom}");
        assert!(top > 1.4 && top < 1.75, "hat top at {top}");
    }
}
