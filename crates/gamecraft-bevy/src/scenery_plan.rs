//! What stands where on the toy railway's table: house lots along the village streets,
//! some 1400 trees, undergrowth, and the keep-out zones between them. Seeded, and without
//! a renderer, so the clearances are tested headless.

use crate::road::{ROAD_HALF, SHOULDER, STREET_Z};
use crate::scenery_mesh::{HouseSpec, Lcg, RoadSection, Species, HOUSE_EAVES, HOUSE_FRONT};
use crate::terrain::{natural, roll, water_distance, Terrain, TABLE_X, TABLE_Z, VILLAGE};
use bevy::math::Vec3;
use std::f32::consts::{PI, TAU};

/// The castle ruin on the hilltop.
pub const CASTLE: (f32, f32) = (0.0, -6.0);
/// The cow pasture inside the west helix: x0, x1, z0, z1.
pub const PASTURE: (f32, f32, f32, f32) = (-126.0, -80.0, -20.0, 22.0);
/// Middle of the church nave.
pub const CHURCH: (f32, f32) = (41.0, 115.5);
/// Nave, tower and porch: x0, x1, z0, z1.
const CHURCH_PLOT: (f32, f32, f32, f32) = (35.0, 47.0, 100.5, 126.0);
/// The cross street through the village: half width, z0, z1.
pub const CROSS_STREET: (f32, f32, f32) = (2.6, 70.0, 122.0);
/// Trees on the table at most, undergrowth and avenue not counted; the spacing rule
/// stops a little short of it.
pub const FOREST: usize = 1500;
/// Undergrowth.
const BUSHES: usize = 260;
/// No trunk nearer to a rail than this.
pub const TRACK_CLEAR: f32 = 9.0;

/// Shortest distance from a point to a rectangle (x0, x1, z0, z1), 0 inside.
fn outside((x0, x1, z0, z1): (f32, f32, f32, f32), x: f32, z: f32) -> f32 {
    let dx = (x0 - x).max(x - x1).max(0.0);
    let dz = (z0 - z).max(z - z1).max(0.0);
    dx.hypot(dz)
}

/// One house on its plot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lot {
    /// Middle of the footprint.
    pub x: f32,
    /// Middle of the footprint.
    pub z: f32,
    /// Turn about the vertical that points the house front (-z) at its street.
    pub yaw: f32,
    /// The house.
    pub spec: HouseSpec,
}

impl Lot {
    /// Distance from the walls, 0 inside.
    #[must_use]
    pub fn distance(&self, x: f32, z: f32) -> f32 {
        let (s, c) = self.yaw.sin_cos();
        let (dx, dz) = (x - self.x, z - self.z);
        // World to house frame: turn back by the yaw.
        let (lx, lz) = (dx * c - dz * s, dx * s + dz * c);
        let (hx, hz) = (self.spec.width / 2.0, self.spec.depth / 2.0);
        outside((-hx, hx, -hz, hz), lx, lz)
    }

    /// Footprint in world axes (the streets run along x and z): x0, x1, z0, z1.
    #[must_use]
    pub fn plot(&self) -> (f32, f32, f32, f32) {
        let turned = self.yaw.sin().abs() > 0.5;
        let (hx, hz) = if turned {
            (self.spec.depth / 2.0, self.spec.width / 2.0)
        } else {
            (self.spec.width / 2.0, self.spec.depth / 2.0)
        };
        (self.x - hx, self.x + hx, self.z - hz, self.z + hz)
    }
}

/// House plots along both streets.
#[must_use]
pub fn lots(terrain: &Terrain) -> Vec<Lot> {
    let mut rng = Lcg(1683);
    let mut out: Vec<Lot> = Vec::new();
    // Front wall far enough back that a balcony or a doorstep stays off the pavement.
    let setback = ROAD_HALF + SHOULDER + HOUSE_FRONT + 0.35;
    let mut add = |x: f32, z: f32, yaw: f32, spec: HouseSpec| {
        let lot = Lot { x, z, yaw, spec };
        let (x0, x1, z0, z1) = lot.plot();
        let corners = [(x0, z0), (x1, z0), (x0, z1), (x1, z1), (x, z0), (x, z1)];
        let clear = corners.iter().all(|&(cx, cz)| {
            terrain.road.distance(cx, cz) > setback - 0.4
                && outside(CHURCH_PLOT, cx, cz) > 2.0
                && terrain.track_distance(cx, cz) > 8.0
        });
        let apart = out.iter().all(|o| {
            let (a0, a1, b0, b1) = o.plot();
            x0 - a1 > 1.5 || a0 - x1 > 1.5 || z0 - b1 > 1.5 || b0 - z1 > 1.5
        });
        if clear && apart {
            out.push(lot);
        }
    };
    let draw = |rng: &mut Lcg, across: (f32, f32)| HouseSpec {
        width: rng.range(across.0, across.1),
        depth: rng.range(7.2, 9.0),
        floors: if rng.unit() < 0.5 { 2 } else { 1 },
        gable_front: rng.unit() < 0.45,
        seed: u32::try_from(rng.pick(10_000)).unwrap_or(0),
    };
    for side in [-1.0_f32, 1.0] {
        let mut x = -78.0_f32;
        while x < 76.0 {
            let spec = draw(&mut rng, (7.2, 10.2));
            let middle = x + spec.width / 2.0;
            // Leave the mouth of the cross street open.
            if middle.abs() < CROSS_STREET.0 + spec.width / 2.0 + 3.0 {
                x += 1.0;
                continue;
            }
            let back = setback + rng.range(0.0, 1.2) + spec.depth / 2.0;
            let yaw = if side < 0.0 { PI } else { 0.0 };
            add(middle, STREET_Z + side * back, yaw, spec);
            x += spec.width + rng.range(2.4, 4.6);
        }
    }
    for side in [-1.0_f32, 1.0] {
        let mut z = CROSS_STREET.1 + 1.0;
        while z < CROSS_STREET.2 - 6.0 {
            let spec = draw(&mut rng, (7.0, 9.2));
            let middle = z + spec.width / 2.0;
            let back = CROSS_STREET.0 + SHOULDER + HOUSE_FRONT + 0.6 + spec.depth / 2.0;
            // The front (-z) has to look towards x = 0.
            add(side * back, middle, side * PI / 2.0, spec);
            z += spec.width + rng.range(2.2, 3.6);
        }
    }
    out
}

/// One tree, ready to be placed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeSite {
    /// Foot of the trunk.
    pub at: Vec3,
    /// What it is.
    pub species: Species,
    /// Which mesh of that species.
    pub variant: usize,
    /// Size against the mesh.
    pub scale: f32,
    /// Turn about the vertical.
    pub yaw: f32,
    /// Lean in x and z, radians.
    pub lean: (f32, f32),
    /// Which leaf tint.
    pub tint: usize,
}

/// Leaf tints to choose from.
pub const TINTS: usize = 4;

impl TreeSite {
    /// Crown radius at most.
    #[must_use]
    pub fn reach(&self) -> f32 {
        self.species.reach() * self.scale
    }
}

fn forest(x: f32, z: f32) -> bool {
    roll(x * 0.6 + 31.0, z * 0.6 - 17.0) > 0.45 || natural(x, z) > 3.5
}

/// A trunk with a crown of radius `reach` may stand here.
#[must_use]
pub fn tree_may_stand(terrain: &Terrain, lots: &[Lot], x: f32, z: f32, reach: f32) -> bool {
    // Shrubs may grow at the bridge; anything taller would hide it.
    let (bridge, _) = terrain.road.bridge_pose();
    let clearing = reach > 2.2 && (x - bridge.x).hypot(z - bridge.z) < 21.0;
    let castle = (x - CASTLE.0).hypot(z - CASTLE.1) < 17.0;
    let vineyard = x.abs() < 34.0 && z > 4.0 && z < 23.0;
    let station = x.abs() < 76.0 && (z.abs() - 56.0).abs() < 20.0;
    let cross = outside(
        (
            -CROSS_STREET.0,
            CROSS_STREET.0,
            CROSS_STREET.1,
            CROSS_STREET.2,
        ),
        x,
        z,
    );
    !(castle
        || clearing
        || vineyard
        || station
        || outside(PASTURE, x, z) < 3.0
        || water_distance(x, z) < 3.0
        || outside(CHURCH_PLOT, x, z) < reach * 0.8 + 0.6
        || cross < reach * 0.6 + 1.2
        || terrain.road.distance(x, z) < ROAD_HALF + SHOULDER + 0.9 + reach * 0.45
        || terrain.track_distance(x, z) < TRACK_CLEAR
        || lots
            .iter()
            .any(|l| l.distance(x, z) < reach * 0.75 + HOUSE_EAVES + 0.2))
}

/// Every tree and shrub on the table.
#[must_use]
pub fn trees(terrain: &Terrain, lots: &[Lot]) -> Vec<TreeSite> {
    let mut rng = Lcg(2026);
    let mut out: Vec<TreeSite> = Vec::new();
    avenue(terrain, lots, &mut out, &mut rng);
    let lined = out.len();
    for _ in 0..40_000 {
        if out.len() >= FOREST + lined {
            break;
        }
        let x = rng.range(-TABLE_X + 5.0, TABLE_X - 5.0);
        let z = rng.range(-TABLE_Z + 5.0, TABLE_Z - 5.0);
        let village = outside(VILLAGE, x, z) < 4.0;
        let fields = x.abs() > 152.0 || z < -98.0;
        let keep = if village {
            0.16
        } else if fields {
            0.03
        } else if forest(x, z) {
            0.9
        } else {
            0.045
        };
        if rng.unit() > keep {
            continue;
        }
        let ground = natural(x, z);
        let stand = roll(x * 1.7 + 5.0, z * 1.7 - 3.0);
        let spruce = if village {
            0.12
        } else if ground > 3.5 {
            0.72
        } else if stand > 0.15 {
            0.62
        } else {
            0.12
        };
        let birch = if water_distance(x, z) < 16.0 {
            0.42
        } else {
            0.14
        };
        let species = if rng.unit() < spruce {
            Species::Spruce
        } else if rng.unit() < birch {
            Species::Birch
        } else {
            Species::Broadleaf
        };
        let scale = if village {
            rng.range(0.55, 0.8)
        } else {
            rng.range(0.62, 1.12)
        };
        place(
            terrain,
            lots,
            &mut out,
            (x, z),
            (species, scale),
            0.44,
            &mut rng,
        );
    }
    let grown = out.len();
    for _ in 0..12_000 {
        if out.len() >= grown + BUSHES {
            break;
        }
        let x = rng.range(-TABLE_X + 4.0, TABLE_X - 4.0);
        let z = rng.range(-TABLE_Z + 4.0, TABLE_Z - 4.0);
        // Along the banks, at the forest edge and in the gardens.
        let bank = water_distance(x, z) < 8.0;
        let edge = forest(x, z) != forest(x + 7.0, z) || forest(x, z) != forest(x, z + 7.0);
        let garden = outside(VILLAGE, x, z) < 1.0;
        let keep = if bank || edge {
            0.6
        } else if garden {
            0.3
        } else {
            0.02
        };
        if rng.unit() < keep {
            let scale = rng.range(0.6, 1.25);
            place(
                terrain,
                lots,
                &mut out,
                (x, z),
                (Species::Bush, scale),
                0.4,
                &mut rng,
            );
        }
    }
    out
}

/// Put one tree down if the ground is free and the neighbours leave it room: `share` of
/// the two crown radii.
fn place(
    terrain: &Terrain,
    lots: &[Lot],
    out: &mut Vec<TreeSite>,
    (x, z): (f32, f32),
    (species, scale): (Species, f32),
    share: f32,
    rng: &mut Lcg,
) {
    let reach = species.reach() * scale;
    let crowded = out
        .iter()
        .any(|o| (o.at.x - x).hypot(o.at.z - z) < (o.reach() + reach) * share);
    if crowded || !tree_may_stand(terrain, lots, x, z, reach) {
        return;
    }
    out.push(TreeSite {
        at: Vec3::new(x, terrain.height(x, z), z),
        species,
        variant: rng.pick(species.variants()),
        scale,
        yaw: rng.range(0.0, TAU),
        lean: (rng.range(-0.045, 0.045), rng.range(-0.045, 0.045)),
        tint: rng.pick(TINTS),
    });
}

/// Birches in two rows where the road crosses the open fields.
fn avenue(terrain: &Terrain, lots: &[Lot], out: &mut Vec<TreeSite>, rng: &mut Lcg) {
    for p in terrain.road.points.iter().step_by(10) {
        let west = p.at.x > -192.0 && p.at.x < -88.0;
        let east = p.at.x > 124.0 && p.at.x < 192.0;
        if !(west || east) {
            continue;
        }
        for side in [-1.0_f32, 1.0] {
            let foot = p.at + p.side() * side * (6.6 + rng.range(-0.2, 0.2));
            let scale = rng.range(0.68, 0.86);
            place(
                terrain,
                lots,
                out,
                (foot.x, foot.z),
                (Species::Birch, scale),
                0.3,
                rng,
            );
        }
    }
}

/// Cross-sections of the main road, narrower on the bridge, with centre dashes.
#[must_use]
pub fn road_sections(terrain: &Terrain) -> Vec<RoadSection> {
    terrain
        .road
        .points
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let half_road = crate::road::BRIDGE_ROAD;
            let away = (p.from_bridge.abs() - crate::road::BRIDGE_HALF).clamp(0.0, 6.0) / 6.0;
            RoadSection {
                at: p.at,
                side: p.side(),
                half: half_road + (ROAD_HALF - half_road) * away,
                shoulder: SHOULDER * away,
                // Not across the mouth of the side street.
                dash: k % 6 < 3 && p.at.x.abs() > 5.0,
            }
        })
        .collect()
}

/// The two halves of the cross street, meeting the main road under its pavement.
#[must_use]
pub fn side_street_sections(terrain: &Terrain) -> [Vec<RoadSection>; 2] {
    let run = |from: f32, to: f32| {
        let mut out = Vec::new();
        let mut z = from;
        loop {
            out.push(RoadSection {
                at: Vec3::new(0.0, terrain.height(0.0, z) + 0.095, z),
                side: Vec3::NEG_X,
                half: CROSS_STREET.0,
                shoulder: SHOULDER,
                dash: false,
            });
            if z >= to {
                return out;
            }
            z = (z + 2.0).min(to);
        }
    };
    let kerb = ROAD_HALF + SHOULDER * 0.4;
    [
        run(CROSS_STREET.1, STREET_Z - kerb),
        run(STREET_Z + kerb, CROSS_STREET.2),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::road::{BRIDGE_HALF, BRIDGE_ROAD};
    use crate::scenery_mesh::PARAPET;
    use crate::terrain::WATER_Y;
    use gamecraft_sim::rail::Layout;

    fn table() -> (Terrain, Vec<Lot>, Vec<TreeSite>) {
        let terrain = Terrain::new(&Layout::toy_table(1.5));
        let lots = lots(&terrain);
        let trees = trees(&terrain, &lots);
        (terrain, lots, trees)
    }

    #[test]
    fn the_same_seed_plants_the_same_table() {
        let (_, lots_a, trees_a) = table();
        let (_, lots_b, trees_b) = table();
        assert_eq!(lots_a, lots_b);
        assert_eq!(trees_a, trees_b);
        assert!(trees_a.len() > 1400, "only {} trees", trees_a.len());
        assert!(lots_a.len() >= 20, "only {} houses", lots_a.len());
        for s in Species::ALL {
            let n = trees_a.iter().filter(|t| t.species == s).count();
            assert!(n > 100, "only {n} of {s:?}");
        }
    }

    // The limits here are written out again on purpose, not taken from `tree_may_stand`:
    // a mistake there must not be able to move the goalposts.
    #[test]
    fn no_tree_stands_where_it_must_not() {
        let (terrain, lots, trees) = table();
        for t in &trees {
            let (x, z) = (t.at.x, t.at.z);
            let name = format!("{:?} at ({x:.1}, {z:.1})", t.species);
            assert!(terrain.track_distance(x, z) > 8.5, "{name} on the track");
            assert!(terrain.road.distance(x, z) > 4.7, "{name} on the road");
            assert!(
                !(x.abs() < 3.6 && (70.0..122.0).contains(&z)),
                "{name} on the side street"
            );
            assert!(water_distance(x, z) > 2.5, "{name} in the water");
            assert!(t.at.y > WATER_Y + 0.1, "{name} below the water line");
            let (along, across) = terrain.road.on_bridge_frame(x, z);
            assert!(
                along.abs() > BRIDGE_HALF + 0.5 || across.abs() > BRIDGE_ROAD + PARAPET + 0.8,
                "{name} in the bridge"
            );
            for l in &lots {
                assert!(l.distance(x, z) > 1.0, "{name} in a house");
            }
            let (x0, x1, z0, z1) = CHURCH_PLOT;
            assert!(
                outside((x0, x1, z0, z1), x, z) > 1.0,
                "{name} in the church"
            );
            assert!(x.abs() < TABLE_X - 2.0 && z.abs() < TABLE_Z - 2.0, "{name}");
        }
    }

    #[test]
    fn trees_stand_on_the_ground() {
        let (terrain, _, trees) = table();
        for t in trees.iter().step_by(9) {
            let ground = terrain.height(t.at.x, t.at.z);
            assert!((t.at.y - ground).abs() < 1e-3);
        }
    }

    #[test]
    fn houses_keep_off_roads_rails_and_each_other() {
        let (terrain, lots, _) = table();
        for (k, l) in lots.iter().enumerate() {
            let (x0, x1, z0, z1) = l.plot();
            for i in 0..=8_u8 {
                let f = f32::from(i) / 8.0;
                let (x, z) = (x0 + (x1 - x0) * f, z0 + (z1 - z0) * f);
                for (px, pz) in [(x, z0), (x, z1), (x0, z), (x1, z)] {
                    let road = terrain.road.distance(px, pz);
                    assert!(road > ROAD_HALF + SHOULDER + 1.0, "house {k}: road {road}");
                    assert!(
                        px.abs() > CROSS_STREET.0 + SHOULDER,
                        "house {k}: side street"
                    );
                    assert!(terrain.track_distance(px, pz) > 6.0, "house {k}: track");
                    assert!(water_distance(px, pz) > 4.0, "house {k}: water");
                    let sag = terrain.height(l.x, l.z) - terrain.height(px, pz);
                    assert!(sag < 0.75, "house {k} hangs {sag} m over the ground");
                }
            }
            for o in lots.iter().skip(k + 1) {
                let (a0, a1, b0, b1) = o.plot();
                let gap = (x0 - a1).max(a0 - x1).max((z0 - b1).max(b0 - z1));
                assert!(gap > 1.4, "house {k} is {gap} m from its neighbour");
            }
        }
    }
}
