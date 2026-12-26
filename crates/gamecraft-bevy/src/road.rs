//! The road through the toy railway's table: in from the west edge, along the village
//! main street, over the river on a stone arch bridge, out at the east edge.
//!
//! The path is a chain of straights and arcs, sampled every metre. The terrain is shaped
//! to it (`terrain.rs`), the bridge is measured from it, and the cars drive along it, so
//! the three can never disagree. No renderer here.

use crate::scenery_mesh::BridgeSpec;
use crate::terrain::{natural, water_distance};
use bevy::math::Vec3;

/// Half the asphalt.
pub const ROAD_HALF: f32 = 3.25;
/// Gravel (or pavement) on each side of it.
pub const SHOULDER: f32 = 0.65;
/// Road surface above the ground beside it.
pub const ROAD_LIFT: f32 = 0.12;
/// Main street centre line.
pub const STREET_Z: f32 = 96.0;
/// Road surface at the crown of the bridge.
const CROWN_Y: f32 = 2.75;
/// The road climbs to the bridge over this distance on each side.
const CLIMB: f32 = 27.0;
/// Half the masonry of the bridge, along the road.
pub const BRIDGE_HALF: f32 = 12.6;
/// Half the opening of the arch.
const BRIDGE_SPAN: f32 = 7.9;
/// Half the clear width on the bridge.
pub const BRIDGE_ROAD: f32 = 3.0;
/// Where the arch springs: just above the water.
const SPRING_Y: f32 = -0.6;
/// Samples either side that smooth the ground into a road.
const EASE: usize = 22;

/// One sample of the centre line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadPoint {
    /// Surface position.
    pub at: Vec3,
    /// Level direction of travel, eastbound.
    pub dir: Vec3,
    /// Distance along the road from the middle of the bridge, negative to the west.
    pub from_bridge: f32,
}

impl RoadPoint {
    /// The point stands on the bridge rather than on the ground.
    #[must_use]
    pub fn on_bridge(&self) -> bool {
        self.from_bridge.abs() < BRIDGE_HALF - 0.6
    }

    /// Level, to the south side when driving east.
    #[must_use]
    pub fn side(&self) -> Vec3 {
        Vec3::new(-self.dir.z, 0.0, self.dir.x)
    }
}

/// The whole road.
#[derive(Debug, Clone, PartialEq)]
pub struct Road {
    /// Centre line, one sample per metre, west to east.
    pub points: Vec<RoadPoint>,
}

/// Straights and arcs: (length in metres, turn in radians, positive towards the south).
const PATH: [(u16, f32); 8] = [
    (48, 0.0),
    (22, -0.367),
    (22, 0.367),
    (177, 0.0),
    (11, -0.598),
    (27, 0.0),
    (24, 0.70),
    (110, 0.0),
];
const START: (f32, f32) = (-199.0, 104.0);
/// The road ends here, one metre inside the table frame.
const EAST_END: f32 = 199.0;

impl Default for Road {
    fn default() -> Self {
        Self::new()
    }
}

impl Road {
    /// Lay the road over the natural ground.
    #[must_use]
    pub fn new() -> Self {
        let (mut x, mut z) = START;
        let mut heading = 0.0_f32;
        let mut line: Vec<(f32, f32, f32)> = vec![(x, z, heading)];
        for (length, turn) in PATH {
            let bend = turn / f32::from(length);
            for _ in 0..length {
                let middle = heading + bend / 2.0;
                x += middle.cos();
                z += middle.sin();
                heading += bend;
                if x <= EAST_END {
                    line.push((x, z, heading));
                }
            }
        }
        // The bridge sits where the road is deepest over the river.
        let middle = line
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| water_distance(a.0, a.1).total_cmp(&water_distance(b.0, b.1)))
            .map_or(0, |(k, _)| k);
        let ground: Vec<f32> = line.iter().map(|&(x, z, _)| natural(x, z)).collect();
        let count = |n: usize| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
        let points = line
            .iter()
            .enumerate()
            .map(|(k, &(x, z, heading))| {
                let from_bridge = count(k) - count(middle);
                let near = ground
                    .iter()
                    .skip(k.saturating_sub(EASE))
                    .take((k + EASE + 1).min(ground.len()) - k.saturating_sub(EASE));
                let base = near.clone().sum::<f32>() / count(near.count().max(1)) + ROAD_LIFT;
                let t = (1.0 - from_bridge.abs() / CLIMB).clamp(0.0, 1.0);
                let climb = t * t * (3.0 - 2.0 * t);
                RoadPoint {
                    at: Vec3::new(x, base + (CROWN_Y - base) * climb, z),
                    dir: Vec3::new(heading.cos(), 0.0, heading.sin()),
                    from_bridge,
                }
            })
            .collect();
        Self { points }
    }

    /// Length in metres.
    #[must_use]
    pub fn length(&self) -> f32 {
        f32::from(u16::try_from(self.points.len().saturating_sub(1)).unwrap_or(u16::MAX))
    }

    /// Position and slope-following direction `s` metres from the west end.
    #[must_use]
    pub fn at(&self, s: f32) -> (Vec3, Vec3) {
        let mut left = s.clamp(0.0, self.length());
        for pair in self.points.windows(2) {
            if left <= 1.0 {
                let step = pair[1].at - pair[0].at;
                return (pair[0].at + step * left, step.normalize_or_zero());
            }
            left -= 1.0;
        }
        (Vec3::ZERO, Vec3::X)
    }

    /// Distance from the centre line and surface height there. `ground` leaves out the
    /// stretch that stands on the bridge.
    #[must_use]
    pub fn nearest(&self, x: f32, z: f32, ground: bool) -> Option<(f32, f32)> {
        self.points
            .iter()
            .filter(|p| !(ground && p.on_bridge()))
            .map(|p| ((p.at.x - x).powi(2) + (p.at.z - z).powi(2), p.at.y))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(d2, y)| (d2.sqrt(), y))
    }

    /// Distance to the centre line, bridge included.
    #[must_use]
    pub fn distance(&self, x: f32, z: f32) -> f32 {
        self.nearest(x, z, false).map_or(f32::INFINITY, |(d, _)| d)
    }

    /// Middle of the bridge and its direction.
    #[must_use]
    pub fn bridge_pose(&self) -> (Vec3, Vec3) {
        self.points
            .iter()
            .min_by(|a, b| a.from_bridge.abs().total_cmp(&b.from_bridge.abs()))
            .map_or((Vec3::ZERO, Vec3::X), |p| (p.at, p.dir))
    }

    /// The bridge, measured from the road that crosses it.
    #[must_use]
    pub fn bridge(&self) -> BridgeSpec {
        let steps = 36_u16;
        let height = |u: f32| {
            let after = self
                .points
                .iter()
                .position(|p| p.from_bridge >= u)
                .unwrap_or(0);
            let (Some(a), Some(b)) = (
                self.points.get(after.saturating_sub(1)),
                self.points.get(after),
            ) else {
                return CROWN_Y;
            };
            b.at.y + (a.at.y - b.at.y) * (b.from_bridge - u).clamp(0.0, 1.0)
        };
        BridgeSpec {
            deck: (0..=steps)
                .map(|k| height(BRIDGE_HALF * (2.0 * f32::from(k) / f32::from(steps) - 1.0)))
                .collect(),
            half_length: BRIDGE_HALF,
            half_span: BRIDGE_SPAN,
            spring: SPRING_Y,
            foot: -3.2,
            half_road: BRIDGE_ROAD,
            seed: 1755,
        }
    }

    /// From world to bridge coordinates: (along, across).
    #[must_use]
    pub fn on_bridge_frame(&self, x: f32, z: f32) -> (f32, f32) {
        let (at, dir) = self.bridge_pose();
        let (dx, dz) = (x - at.x, z - at.z);
        (dx * dir.x + dz * dir.z, dz * dir.x - dx * dir.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenery_mesh::{stone_bridge, PARAPET};
    use crate::terrain::{Terrain, TABLE_X, WATER_Y};
    use gamecraft_sim::rail::Layout;

    fn terrain() -> Terrain {
        Terrain::new(&Layout::toy_table(1.5))
    }

    #[test]
    fn the_road_crosses_the_whole_table_smoothly() {
        let road = Road::new();
        let (first, last) = (road.points.first(), road.points.last());
        assert!(first.is_some_and(|p| p.at.x < 2.0 - TABLE_X));
        assert!(last.is_some_and(|p| p.at.x > TABLE_X - 3.0));
        for pair in road.points.windows(2) {
            let step = pair[1].at - pair[0].at;
            assert!((step.length() - 1.0).abs() < 0.05);
            assert!(step.y.abs() < 0.16, "slope {} at {}", step.y, pair[0].at);
            assert!(
                pair[0].dir.dot(pair[1].dir) > 0.995,
                "kink at {}",
                pair[0].at
            );
        }
    }

    #[test]
    fn the_main_street_runs_straight_through_the_village() {
        let road = Road::new();
        for p in road
            .points
            .iter()
            .filter(|p| p.at.x > -84.0 && p.at.x < 60.0)
        {
            assert!((p.at.z - STREET_Z).abs() < 0.25, "street at {}", p.at);
        }
    }

    #[test]
    fn the_ground_carries_the_road() {
        let t = terrain();
        for p in t
            .road
            .points
            .iter()
            .filter(|p| p.from_bridge.abs() > BRIDGE_HALF)
        {
            for v in [-ROAD_HALF, 0.0, ROAD_HALF] {
                let q = p.at + p.side() * v;
                let gap = p.at.y - t.height(q.x, q.z);
                assert!(
                    (0.02..0.3).contains(&gap),
                    "road {gap} m above ground at {q}"
                );
            }
        }
    }

    #[test]
    fn the_road_keeps_away_from_the_railway() {
        let t = terrain();
        for p in &t.road.points {
            let d = t.track_distance(p.at.x, p.at.z);
            assert!(d > 15.0, "track {d} m from the road at {}", p.at);
        }
    }

    #[test]
    fn the_bridge_clears_water_and_rails() {
        let t = terrain();
        let spec = t.road.bridge();
        let (at, dir) = t.road.bridge_pose();
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let outer = spec.half_road + PARAPET + 0.2;
        // Every wet spot under the deck lies inside the opening, with air above it.
        let mut wet = 0_u32;
        for iu in -130..=130_i16 {
            for iv in -9..=9_i16 {
                let (u, v) = (f32::from(iu) * 0.1, f32::from(iv) / 9.0 * outer);
                let p = at + dir * u + side * v;
                if t.height(p.x, p.z) < WATER_Y {
                    wet += 1;
                    let roof = spec.soffit(u);
                    assert!(
                        roof.is_some_and(|y| y > WATER_Y + 0.35),
                        "masonry in the water at u {u}, v {v}: {roof:?}"
                    );
                }
            }
        }
        assert!(wet > 500, "the bridge stands on dry land: {wet}");
        assert!(spec.soffit(0.0).is_some_and(|y| y > WATER_Y + 2.5));
        // The whole mesh, parapets and end posts included, against every rail sample
        // (the piers stand on the centre line, so this covers them too).
        for p in stone_bridge(&spec).positions {
            let q = at + dir * p[0] + side * p[2];
            let d = t.track_distance(q.x, q.z);
            assert!(d > 15.0, "bridge {d} m from the track");
        }
    }

    #[test]
    fn the_bridge_ends_are_held_by_the_banks() {
        let t = terrain();
        let (at, dir) = t.road.bridge_pose();
        for end in [-1.0_f32, 1.0] {
            let p = at + dir * end * (BRIDGE_HALF - 0.2);
            let deck = t.road.bridge().deck_at(end * BRIDGE_HALF);
            let gap = deck - t.height(p.x, p.z);
            assert!(
                (0.0..0.5).contains(&gap),
                "{gap} m of air at the end of the bridge"
            );
        }
    }
}
