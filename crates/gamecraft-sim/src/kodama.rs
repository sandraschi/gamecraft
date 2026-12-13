//! Kodama: four seasons in a forest valley, a seeded, deterministic flocking sim.
//!
//! The player is a forest spirit. They never steer the creatures; they set charms on
//! the ground and the creatures' own behaviour does the rest:
//!
//! - a **lantern** draws creatures within its reach (and settles them when it stands
//!   inside a shrine),
//! - a **wind** charm blows along its direction over a strip of ground,
//! - an **oni mask** frightens: creatures keep a little away from it and hawks will
//!   not come near it.
//!
//! Each level is one valley with one to three shrines. A shrine wakes when enough
//! creatures gather inside it and stay for a moment; all shrines awake wins the level.
//! The four seasons bring four creatures with their own rules:
//!
//! - **Spring, koi**: they can only swim in the river and its ponds.
//! - **Summer, fireflies**: each one flashes on its own clock and pulls its neighbours'
//!   clocks towards its own; a shrine only wakes for a swarm that flashes together.
//!   A lantern is a steady pacemaker.
//! - **Autumn, starlings**: a big flock, and hawks hunting it.
//! - **Winter, cranes**: they live in pairs and only count with their partner close; a
//!   blizzard pushes the whole valley one way.
//!
//! Agents are parallel arrays, steering reads the previous state only and neighbours
//! come from a counting-sort grid, so a level replays bit-identically from its seed,
//! as in [`crate::flock`]. No dependencies, no unsafe.
#![allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::DT;
use std::f32::consts::TAU;

/// Side of the square valley in world units (metres).
pub const ARENA: f32 = 300.0;
/// Reach of a lantern: creatures further away do not feel it.
pub const LANTERN_RANGE: f32 = 80.0;
/// Length of the strip a wind charm blows over.
pub const WIND_LENGTH: f32 = 70.0;
/// Half width of that strip.
pub const WIND_HALF_WIDTH: f32 = 22.0;
/// Creatures keep this far from an oni mask.
pub const FEAR_RANGE: f32 = 22.0;
/// Hawks keep this far from an oni mask.
pub const FEAR_HAWK_RANGE: f32 = 70.0;
/// Radius of a shrine's precinct.
pub const SHRINE_RADIUS: f32 = 18.0;
/// Steps a shrine must be held to wake (1.5 seconds).
pub const WAKE_STEPS: u32 = 90;
/// Firefly swarms must flash at least this much together (order parameter).
pub const SYNC_NEEDED: f32 = 0.7;
/// A firefly is lit for this part of its cycle.
pub const FLASH: f32 = 0.16;

const CELL: f32 = 10.0;
const GRID: usize = 30;
const NEIGHBOUR_CAP: f32 = 24.0;
const WIND_PUSH: f32 = 30.0;
const TREE_MARGIN: f32 = 8.0;
const WALL_MARGIN: f32 = 14.0;
const SETTLE_SPEED: f32 = 3.0;
const WATER_CELL: f32 = 2.0;
const WATER_GRID: usize = 150;
const HAWK_SPEED: f32 = 20.0;
const HAWK_TURN: f32 = 55.0;
const HAWK_SIGHT: f32 = 120.0;
const FLEE_RANGE: f32 = 40.0;
const CATCH: f32 = 5.0;
const CATCH_COOLDOWN: u32 = 8;
const SYNC_PULL: f32 = 0.9;
const PACEMAKER_PULL: f32 = 0.8;
const PACEMAKER_RANGE: f32 = 45.0;
const PARTNER_PULL: f32 = 1.4;

/// The four seasons and their creatures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Season {
    /// Spring: koi in the river.
    Spring,
    /// Summer night: fireflies over the paddies.
    Summer,
    /// Autumn dusk: starlings, and hawks.
    Autumn,
    /// Winter: pairs of cranes in a blizzard.
    Winter,
}

impl Season {
    /// All four, in campaign order.
    pub const ALL: [Self; 4] = [Self::Spring, Self::Summer, Self::Autumn, Self::Winter];

    /// Display name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Autumn => "Autumn",
            Self::Winter => "Winter",
        }
    }

    /// The creature of the season.
    #[must_use]
    pub const fn creature(self) -> &'static str {
        match self {
            Self::Spring => "koi",
            Self::Summer => "fireflies",
            Self::Autumn => "starlings",
            Self::Winter => "cranes",
        }
    }

    /// How the season's creatures move.
    #[must_use]
    pub const fn species(self) -> Species {
        match self {
            Self::Spring => Species {
                count: 900,
                perception: 8.0,
                separation: 1.6,
                cruise: 7.0,
                min_speed: 2.0,
                max_accel: 30.0,
                align: 1.2,
                cohere: 0.25,
                wobble: 3.0,
                need: 0.6,
            },
            Self::Summer => Species {
                count: 3000,
                perception: 8.0,
                separation: 1.2,
                cruise: 5.0,
                min_speed: 1.5,
                max_accel: 25.0,
                align: 0.4,
                cohere: 0.15,
                wobble: 6.0,
                need: 0.5,
            },
            Self::Autumn => Species {
                count: 8000,
                perception: 10.0,
                separation: 2.0,
                cruise: 14.0,
                min_speed: 5.0,
                max_accel: 45.0,
                align: 2.2,
                cohere: 0.35,
                wobble: 2.0,
                need: 0.6,
            },
            Self::Winter => Species {
                count: 300,
                perception: 10.0,
                separation: 3.5,
                cruise: 6.0,
                min_speed: 1.0,
                max_accel: 20.0,
                align: 1.0,
                cohere: 0.2,
                wobble: 1.5,
                need: 0.6,
            },
        }
    }
}

/// Movement constants of a creature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Species {
    /// Creatures in the valley at full size.
    pub count: usize,
    /// How far a creature sees its neighbours (at most the grid cell).
    pub perception: f32,
    /// Neighbours closer than this push apart.
    pub separation: f32,
    /// Top speed when calm.
    pub cruise: f32,
    /// Slowest speed.
    pub min_speed: f32,
    /// Steering limit.
    pub max_accel: f32,
    /// Weight of matching neighbours' heading.
    pub align: f32,
    /// Weight of drifting to neighbours' centre.
    pub cohere: f32,
    /// Random wander.
    pub wobble: f32,
    /// Share of the living creatures a shrine needs.
    pub need: f32,
}

/// A circle on the ground: a tree, a pond or a shrine precinct.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Disc {
    /// Centre x.
    pub x: f32,
    /// Centre y.
    pub y: f32,
    /// Radius.
    pub r: f32,
}

/// What a charm does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CharmKind {
    /// Draws creatures in.
    Lantern,
    /// Blows along its direction.
    Wind,
    /// Frightens creatures a little and hawks a lot.
    Fear,
}

/// A charm set on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Charm {
    /// What it does.
    pub kind: CharmKind,
    /// Position x.
    pub x: f32,
    /// Position y.
    pub y: f32,
    /// Unit direction (wind only).
    pub dir: (f32, f32),
}

/// One action per step.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Order {
    /// Nothing.
    #[default]
    None,
    /// Set a new charm (refused when the valley's charm limit is reached).
    Place(Charm),
    /// Pick a charm up and set it down elsewhere (same kind).
    Move(usize, f32, f32, (f32, f32)),
    /// Pick a charm up.
    Remove(usize),
}

/// A level: one valley in one season.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    /// Name of the valley.
    pub name: &'static str,
    /// Season (and creature).
    pub season: Season,
    /// Generator seed.
    pub seed: u64,
    /// Where the creatures start.
    pub start: (f32, f32),
    /// Trees (obstacles).
    pub trees: Vec<Disc>,
    /// Shrines, in the order the route visits them.
    pub shrines: Vec<Disc>,
    /// For each shrine, a path from the previous one (or the start): the river in
    /// spring, the open way otherwise. The autopilot walks its lantern along it.
    pub routes: Vec<Vec<(f32, f32)>>,
    /// Spring: river and ponds (capsules along the routes, discs at the ends).
    pub water: bool,
    /// Autumn: hawks.
    pub hawks: usize,
    /// Winter: the blizzard's push (metres per second squared).
    pub gust: (f32, f32),
    /// Charms that may stand at once.
    pub max_charms: usize,
    /// Steps before night falls on the attempt (60 per second).
    pub time_limit: u32,
}

/// A predator (autumn).
#[derive(Debug, Clone, PartialEq)]
pub struct Hawk {
    /// Position x.
    pub x: f32,
    /// Position y.
    pub y: f32,
    /// Velocity x.
    pub vx: f32,
    /// Velocity y.
    pub vy: f32,
    tx: f32,
    ty: f32,
    cooldown: u32,
}

/// Counters for the HUD, the gate and the tests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GardenStats {
    /// Steps taken.
    pub tick: u32,
    /// Creatures alive.
    pub alive: usize,
    /// Creatures taken by hawks.
    pub eaten: usize,
    /// Shrines awake.
    pub awake: usize,
    /// Shrines in the valley.
    pub shrines: usize,
    /// Won.
    pub won: bool,
    /// Lost (night fell, or too few creatures left).
    pub lost: bool,
}

/// Bounded grid of the river: which cells are water, and how deep (cells to the bank).
#[derive(Debug, Clone)]
struct Water {
    depth: Vec<u8>,
}

impl Water {
    fn build(level: &Level) -> Self {
        let n = WATER_GRID;
        let mut wet = vec![false; n * n];
        let mut ponds: Vec<Disc> = vec![Disc {
            x: level.start.0,
            y: level.start.1,
            r: 24.0,
        }];
        ponds.extend(level.shrines.iter().map(|s| Disc {
            x: s.x,
            y: s.y,
            r: s.r + 7.0,
        }));
        for cy in 0..n {
            for cx in 0..n {
                let (x, y) = (
                    (cx as f32 + 0.5) * WATER_CELL,
                    (cy as f32 + 0.5) * WATER_CELL,
                );
                let in_pond = ponds.iter().any(|p| dist(x, y, p.x, p.y) < p.r);
                let in_river = level
                    .routes
                    .iter()
                    .any(|r| r.windows(2).any(|w| seg_dist(x, y, w[0], w[1]) < 9.0));
                wet[cy * n + cx] = in_pond || in_river;
            }
        }
        // depth: breadth-first distance (in cells) from the nearest dry cell
        let mut depth = vec![u8::MAX; n * n];
        let mut queue = std::collections::VecDeque::new();
        for i in 0..n * n {
            if !wet[i] {
                depth[i] = 0;
                queue.push_back(i);
            }
        }
        while let Some(i) = queue.pop_front() {
            let (cx, cy) = (i % n, i / n);
            let d = depth[i];
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                if nx < 0 || ny < 0 || nx >= n as i32 || ny >= n as i32 {
                    continue;
                }
                let j = ny as usize * n + nx as usize;
                if depth[j] == u8::MAX {
                    depth[j] = d.saturating_add(1);
                    queue.push_back(j);
                }
            }
        }
        Self { depth }
    }

    fn cell(x: f32, y: f32) -> usize {
        let cx = ((x / WATER_CELL) as usize).min(WATER_GRID - 1);
        let cy = ((y / WATER_CELL) as usize).min(WATER_GRID - 1);
        cy * WATER_GRID + cx
    }

    fn depth_at(&self, x: f32, y: f32) -> u8 {
        self.depth[Self::cell(x, y)]
    }

    fn wet(&self, x: f32, y: f32) -> bool {
        self.depth_at(x, y) > 0
    }

    /// Push towards deeper water near the bank.
    fn push(&self, x: f32, y: f32) -> (f32, f32) {
        let d = self.depth_at(x, y);
        if d >= 3 {
            return (0.0, 0.0);
        }
        let s = WATER_CELL;
        let gx = f32::from(self.depth_at((x + s).min(ARENA - 0.1), y))
            - f32::from(self.depth_at((x - s).max(0.0), y));
        let gy = f32::from(self.depth_at(x, (y + s).min(ARENA - 0.1)))
            - f32::from(self.depth_at(x, (y - s).max(0.0)));
        let k = f32::from(3 - d) * 12.0;
        (gx * k, gy * k)
    }
}

/// The whole valley.
#[derive(Debug, Clone)]
pub struct Garden {
    /// The level.
    pub level: Level,
    /// The creature's movement constants.
    pub species: Species,
    /// Positions x.
    pub px: Vec<f32>,
    /// Positions y.
    pub py: Vec<f32>,
    /// Velocities x.
    pub vx: Vec<f32>,
    /// Velocities y.
    pub vy: Vec<f32>,
    /// Firefly clocks (0 to 1; lit while below [`FLASH`]). Zero for other creatures.
    pub phase: Vec<f32>,
    /// False once a hawk has taken the creature.
    pub alive: Vec<bool>,
    /// Charms on the ground.
    pub charms: Vec<Charm>,
    /// Hawks (autumn).
    pub hawks: Vec<Hawk>,
    /// Shrines awake.
    pub awake: Vec<bool>,
    /// Steps each shrine has been held (towards [`WAKE_STEPS`]).
    pub hold: Vec<u32>,
    /// Steps taken.
    pub tick: u32,
    omega: Vec<f32>,
    water: Option<Water>,
    eaten: usize,
    live: usize,
    won: bool,
    lost: bool,
    rng: u64,
    grid_start: Vec<u32>,
    grid_items: Vec<u32>,
    next: Vec<(f32, f32, f32)>,
}

fn next_rand(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    ((*state >> 40) as f32) / 16_777_216.0
}

fn wobble(i: usize, tick: u32) -> (f32, f32) {
    let mut s = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(tick).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ 0x94D0_49BB_1331_11EB;
    let a = next_rand(&mut s);
    let b = next_rand(&mut s);
    (a * 2.0 - 1.0, b * 2.0 - 1.0)
}

fn dist(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    (ax - bx).hypot(ay - by)
}

/// Distance from a point to a segment.
fn seg_dist(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 < 1e-6 {
        0.0
    } else {
        (((x - a.0) * dx + (y - a.1) * dy) / l2).clamp(0.0, 1.0)
    };
    dist(x, y, a.0 + dx * t, a.1 + dy * t)
}

fn cell_of(x: f32, y: f32) -> usize {
    let cx = ((x / CELL) as usize).min(GRID - 1);
    let cy = ((y / CELL) as usize).min(GRID - 1);
    cy * GRID + cx
}

/// Shortest signed difference of two clocks, in cycles (-0.5 to 0.5).
fn wrap(d: f32) -> f32 {
    d - d.round()
}

fn resolve(x: &mut f32, y: &mut f32, trees: &[Disc], pad: f32) {
    for p in trees {
        let d = dist(*x, *y, p.x, p.y);
        let min = p.r + pad;
        if d < min {
            let (nx, ny) = if d > 1e-4 {
                ((*x - p.x) / d, (*y - p.y) / d)
            } else {
                (1.0, 0.0)
            };
            *x = p.x + nx * min;
            *y = p.y + ny * min;
        }
    }
    *x = x.clamp(1.0, ARENA - 1.0);
    *y = y.clamp(1.0, ARENA - 1.0);
}

#[derive(Default)]
struct Around {
    n: f32,
    vx: f32,
    vy: f32,
    ox: f32,
    oy: f32,
    sx: f32,
    sy: f32,
    sync: f32,
}

impl Garden {
    /// Set up a level at the season's full size.
    #[must_use]
    pub fn new(level: Level) -> Self {
        let count = level.season.species().count;
        Self::with_count(level, count)
    }

    /// Set up a level with another number of creatures (tests and quick checks).
    #[must_use]
    pub fn with_count(level: Level, count: usize) -> Self {
        let mut species = level.season.species();
        species.count = count;
        let mut rng = level.seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1;
        let n = count;
        let water = level.water.then(|| Water::build(&level));
        let (mut px, mut py, mut vx, mut vy) = (
            Vec::with_capacity(n),
            Vec::with_capacity(n),
            Vec::with_capacity(n),
            Vec::with_capacity(n),
        );
        let (mut phase, mut omega) = (Vec::with_capacity(n), Vec::with_capacity(n));
        let spawn = if level.season == Season::Winter {
            22.0
        } else {
            18.0
        };
        for i in 0..n {
            // cranes start beside their partner
            let (x, y) = if level.season == Season::Winter && i % 2 == 1 {
                (px[i - 1] + 1.5, py[i - 1])
            } else {
                let a = next_rand(&mut rng) * TAU;
                let r = next_rand(&mut rng).sqrt() * spawn;
                (level.start.0 + a.cos() * r, level.start.1 + a.sin() * r)
            };
            let h = next_rand(&mut rng) * TAU;
            px.push(x);
            py.push(y);
            vx.push(h.cos() * species.min_speed);
            vy.push(h.sin() * species.min_speed);
            if level.season == Season::Summer {
                phase.push(next_rand(&mut rng));
                omega.push(0.9 + next_rand(&mut rng) * 0.2);
            } else {
                phase.push(0.0);
                omega.push(0.0);
            }
        }
        let hawks = (0..level.hawks)
            .map(|k| {
                let a = (k as f32 + 0.5) / level.hawks.max(1) as f32 * TAU;
                let (x, y) = (150.0 + a.cos() * 100.0, 150.0 + a.sin() * 100.0);
                Hawk {
                    x,
                    y,
                    vx: 0.0,
                    vy: 0.0,
                    tx: x,
                    ty: y,
                    cooldown: 0,
                }
            })
            .collect();
        let shrines = level.shrines.len();
        Self {
            species,
            px,
            py,
            vx,
            vy,
            phase,
            omega,
            alive: vec![true; n],
            charms: Vec::new(),
            hawks,
            awake: vec![false; shrines],
            hold: vec![0; shrines],
            tick: 0,
            water,
            eaten: 0,
            live: n,
            won: false,
            lost: false,
            rng,
            grid_start: Vec::new(),
            grid_items: Vec::new(),
            next: vec![(0.0, 0.0, 0.0); n],
            level,
        }
    }

    /// Current counters.
    #[must_use]
    pub fn stats(&self) -> GardenStats {
        GardenStats {
            tick: self.tick,
            alive: self.live,
            eaten: self.eaten,
            awake: self.awake.iter().filter(|a| **a).count(),
            shrines: self.awake.len(),
            won: self.won,
            lost: self.lost,
        }
    }

    /// Creatures a shrine needs at the moment.
    #[must_use]
    pub fn needed(&self) -> usize {
        (self.species.count as f32 * self.species.need).ceil() as usize
    }

    /// Is this point in the river (always true outside spring)?
    #[must_use]
    pub fn wet(&self, x: f32, y: f32) -> bool {
        self.water.as_ref().is_none_or(|w| w.wet(x, y))
    }

    /// Does a creature currently show a flash (fireflies) or count as lit?
    #[must_use]
    pub fn lit(&self, i: usize) -> bool {
        self.phase[i] < FLASH
    }

    /// The clock all lanterns beat with (a steady pacemaker for fireflies).
    #[must_use]
    pub fn lantern_phase(&self) -> f32 {
        (self.tick as f32 * DT).fract()
    }

    /// Advance one fixed step.
    pub fn step(&mut self, order: Order) {
        if self.won || self.lost {
            return;
        }
        self.apply(order);
        self.rebuild_grid();
        self.move_creatures();
        self.move_hawks();
        self.tick += 1;
        self.judge();
    }

    /// Keep the creatures moving once the valley is decided (for the picture only:
    /// nothing is judged and hawks rest).
    pub fn idle(&mut self) {
        self.rebuild_grid();
        self.move_creatures();
        self.tick += 1;
    }

    fn apply(&mut self, order: Order) {
        match order {
            Order::None => {}
            Order::Place(mut c) => {
                if self.charms.len() < self.level.max_charms {
                    resolve(&mut c.x, &mut c.y, &self.level.trees, 1.0);
                    self.charms.push(c);
                }
            }
            Order::Move(k, x, y, dir) => {
                if let Some(c) = self.charms.get_mut(k) {
                    let (mut x, mut y) = (x, y);
                    resolve(&mut x, &mut y, &self.level.trees, 1.0);
                    c.x = x;
                    c.y = y;
                    c.dir = dir;
                }
            }
            Order::Remove(k) => {
                if k < self.charms.len() {
                    self.charms.remove(k);
                }
            }
        }
    }

    fn rebuild_grid(&mut self) {
        let cells = GRID * GRID;
        self.grid_start.clear();
        self.grid_start.resize(cells + 1, 0);
        for i in 0..self.px.len() {
            if self.alive[i] {
                self.grid_start[cell_of(self.px[i], self.py[i]) + 1] += 1;
            }
        }
        for c in 0..cells {
            self.grid_start[c + 1] += self.grid_start[c];
        }
        let mut cursor: Vec<u32> = self.grid_start[..cells].to_vec();
        self.grid_items.clear();
        self.grid_items.resize(self.live, 0);
        for i in 0..self.px.len() {
            if self.alive[i] {
                let c = cell_of(self.px[i], self.py[i]);
                self.grid_items[cursor[c] as usize] = i as u32;
                cursor[c] += 1;
            }
        }
    }

    fn around(&self, i: usize) -> Around {
        let (x, y) = (self.px[i], self.py[i]);
        let c = cell_of(x, y);
        let (cx, cy) = (c % GRID, c / GRID);
        let mut a = Around::default();
        let mut cells = [0usize; 9];
        let mut m = 0;
        for gy in cy.saturating_sub(1)..=(cy + 1).min(GRID - 1) {
            for gx in cx.saturating_sub(1)..=(cx + 1).min(GRID - 1) {
                cells[m] = gy * GRID + gx;
                m += 1;
            }
        }
        let p = self.species.perception;
        let sep = self.species.separation;
        let firefly = self.level.season == Season::Summer;
        let rot = (i + self.tick as usize) % m.max(1);
        'scan: for q in 0..m {
            let cell = cells[(q + rot) % m];
            let (lo, hi) = (self.grid_start[cell], self.grid_start[cell + 1]);
            for k in lo..hi {
                let j = self.grid_items[k as usize] as usize;
                if j == i {
                    continue;
                }
                let (dx, dy) = (self.px[j] - x, self.py[j] - y);
                let d2 = dx * dx + dy * dy;
                if d2 > p * p {
                    continue;
                }
                a.n += 1.0;
                a.vx += self.vx[j];
                a.vy += self.vy[j];
                a.ox += dx;
                a.oy += dy;
                if d2 < sep * sep && d2 > 1e-6 {
                    a.sx -= dx / d2;
                    a.sy -= dy / d2;
                }
                if firefly {
                    a.sync += (TAU * wrap(self.phase[j] - self.phase[i])).sin();
                }
                if a.n >= NEIGHBOUR_CAP {
                    break 'scan;
                }
            }
        }
        a
    }

    /// The shrine a point stands in, if any.
    fn shrine_at(&self, x: f32, y: f32) -> Option<usize> {
        self.level
            .shrines
            .iter()
            .position(|s| dist(x, y, s.x, s.y) < s.r)
    }

    /// Steering for one creature, from the previous state only: new velocity and clock.
    fn steer(&self, i: usize) -> (f32, f32, f32) {
        let sp = &self.species;
        let (x, y) = (self.px[i], self.py[i]);
        let a = self.around(i);
        let (mut ax, mut ay) = (0.0, 0.0);
        if a.n > 0.5 {
            let (mvx, mvy) = (a.vx / a.n, a.vy / a.n);
            ax += a.sx * 40.0 + (mvx - self.vx[i]) * sp.align + a.ox / a.n * sp.cohere;
            ay += a.sy * 40.0 + (mvy - self.vy[i]) * sp.align + a.oy / a.n * sp.cohere;
        }
        let mut settle = false;
        let mut panic = false;
        for c in &self.charms {
            let (dx, dy) = (c.x - x, c.y - y);
            let d = dx.hypot(dy).max(0.1);
            match c.kind {
                CharmKind::Lantern => {
                    if d >= LANTERN_RANGE {
                        continue;
                    }
                    let (ux, uy) = (dx / d, dy / d);
                    if let Some(s) = self.shrine_at(c.x, c.y) {
                        let sh = self.level.shrines[s];
                        if dist(x, y, sh.x, sh.y) < sh.r * 1.2 {
                            settle = true;
                            let q = d / sh.r;
                            let k = 6.0 * q + 30.0 * q * q * q;
                            ax += ux * k;
                            ay += uy * k;
                            continue;
                        }
                    }
                    let range = LANTERN_RANGE;
                    let pull = 1.5 + 5.0 * d / range;
                    let swirl = 4.0 * (1.0 - d / range);
                    ax += ux * pull - uy * swirl;
                    ay += uy * pull + ux * swirl;
                }
                CharmKind::Wind => {
                    let (ox, oy) = (x - c.x, y - c.y);
                    let along = ox * c.dir.0 + oy * c.dir.1;
                    let lat = (-ox * c.dir.1 + oy * c.dir.0).abs();
                    if (0.0..WIND_LENGTH).contains(&along) && lat < WIND_HALF_WIDTH {
                        let k = WIND_PUSH * (1.0 - along / WIND_LENGTH * 0.5);
                        ax += c.dir.0 * k;
                        ay += c.dir.1 * k;
                    }
                }
                CharmKind::Fear => {
                    if d < FEAR_RANGE {
                        let k = (1.0 - d / FEAR_RANGE) * 60.0;
                        ax -= dx / d * k;
                        ay -= dy / d * k;
                    }
                }
            }
        }
        for p in &self.level.trees {
            let d = dist(x, y, p.x, p.y);
            let gap = d - p.r;
            if gap < TREE_MARGIN && d > 1e-4 {
                let k = (TREE_MARGIN - gap.max(0.0)) / TREE_MARGIN * 50.0;
                ax += (x - p.x) / d * k;
                ay += (y - p.y) / d * k;
            }
        }
        for h in &self.hawks {
            let d = dist(x, y, h.x, h.y);
            if d < FLEE_RANGE && d > 1e-4 {
                panic = true;
                let k = (1.0 - d / FLEE_RANGE) * 80.0;
                ax += (x - h.x) / d * k;
                ay += (y - h.y) / d * k;
            }
        }
        ax += (WALL_MARGIN - x).max(0.0) * 3.0 - (x - (ARENA - WALL_MARGIN)).max(0.0) * 3.0;
        ay += (WALL_MARGIN - y).max(0.0) * 3.0 - (y - (ARENA - WALL_MARGIN)).max(0.0) * 3.0;
        if let Some(w) = &self.water {
            let (wx, wy) = w.push(x, y);
            ax += wx;
            ay += wy;
        }
        if self.level.season == Season::Winter {
            ax += self.level.gust.0;
            ay += self.level.gust.1;
            let p = i ^ 1;
            if p < self.px.len() && self.alive[p] {
                let (dx, dy) = (self.px[p] - x, self.py[p] - y);
                let d = dx.hypot(dy);
                if d > 2.5 {
                    let k = PARTNER_PULL * (d - 2.5).min(20.0);
                    ax += dx / d * k;
                    ay += dy / d * k;
                }
            }
        }
        let (wx, wy) = wobble(i, self.tick);
        ax += wx * sp.wobble;
        ay += wy * sp.wobble;
        let m = ax.hypot(ay);
        if m > sp.max_accel {
            ax *= sp.max_accel / m;
            ay *= sp.max_accel / m;
        }
        let (mut vx, mut vy) = (self.vx[i] + ax * DT, self.vy[i] + ay * DT);
        let s = vx.hypot(vy).max(1e-4);
        let top = if panic {
            sp.cruise * 1.4
        } else if settle {
            SETTLE_SPEED.min(sp.cruise)
        } else {
            sp.cruise
        };
        let lo = if settle {
            sp.min_speed * 0.5
        } else {
            sp.min_speed
        };
        let clamped = s.clamp(lo, top);
        vx *= clamped / s;
        vy *= clamped / s;
        // firefly clock: own beat, pulled towards neighbours and lanterns
        let mut ph = self.phase[i];
        if self.level.season == Season::Summer {
            let mut dphi = self.omega[i];
            if a.n > 0.5 {
                dphi += SYNC_PULL * a.sync / a.n;
            }
            let lp = self.lantern_phase();
            for c in &self.charms {
                if c.kind == CharmKind::Lantern && dist(x, y, c.x, c.y) < PACEMAKER_RANGE {
                    dphi += PACEMAKER_PULL * (TAU * wrap(lp - ph)).sin();
                }
            }
            ph = (ph + dphi.max(0.2) * DT).fract();
        }
        (vx, vy, ph)
    }

    fn move_creatures(&mut self) {
        let n = self.px.len();
        let mut next = std::mem::take(&mut self.next);
        let threads = if n < 3000 {
            1
        } else {
            std::thread::available_parallelism()
                .map_or(1, usize::from)
                .min(8)
        };
        let chunk = n.div_ceil(threads).max(1);
        let this: &Self = self;
        std::thread::scope(|scope| {
            for (c, out) in next.chunks_mut(chunk).enumerate() {
                scope.spawn(move || {
                    for (k, slot) in out.iter_mut().enumerate() {
                        let i = c * chunk + k;
                        if this.alive[i] {
                            *slot = this.steer(i);
                        }
                    }
                });
            }
        });
        for i in 0..n {
            if !self.alive[i] {
                continue;
            }
            let (vx, vy, ph) = next[i];
            self.phase[i] = ph;
            let (mut x, mut y) = (self.px[i] + vx * DT, self.py[i] + vy * DT);
            resolve(&mut x, &mut y, &self.level.trees, 0.2);
            if self.water.as_ref().is_some_and(|w| !w.wet(x, y)) {
                // koi turn back at the bank
                self.vx[i] = -vx * 0.5;
                self.vy[i] = -vy * 0.5;
                continue;
            }
            self.vx[i] = vx;
            self.vy[i] = vy;
            self.px[i] = x;
            self.py[i] = y;
        }
        self.next = next;
    }

    fn nearest(&self, x: f32, y: f32) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for i in 0..self.px.len() {
            if !self.alive[i] {
                continue;
            }
            let d = dist(x, y, self.px[i], self.py[i]);
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
        best
    }

    fn feared(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.charms
            .iter()
            .filter(|c| c.kind == CharmKind::Fear)
            .map(|c| (c.x, c.y))
            .find(|&(cx, cy)| dist(x, y, cx, cy) < FEAR_HAWK_RANGE)
    }

    fn move_hawks(&mut self) {
        let strike = self.species.count / 1500 + 1;
        for k in 0..self.hawks.len() {
            let (hx, hy) = (self.hawks[k].x, self.hawks[k].y);
            let fear = self.feared(hx, hy);
            let prey = if fear.is_some() {
                None
            } else {
                self.nearest(hx, hy).filter(|&(_, d)| d < HAWK_SIGHT)
            };
            if let Some((fx, fy)) = fear {
                let d = dist(hx, hy, fx, fy).max(1e-3);
                self.hawks[k].tx = (hx + (hx - fx) / d * 120.0).clamp(15.0, ARENA - 15.0);
                self.hawks[k].ty = (hy + (hy - fy) / d * 120.0).clamp(15.0, ARENA - 15.0);
            } else if let Some((i, _)) = prey {
                self.hawks[k].tx = self.px[i] + self.vx[i] * 0.3;
                self.hawks[k].ty = self.py[i] + self.vy[i] * 0.3;
            } else if dist(hx, hy, self.hawks[k].tx, self.hawks[k].ty) < 12.0 {
                self.hawks[k].tx = 25.0 + next_rand(&mut self.rng) * (ARENA - 50.0);
                self.hawks[k].ty = 25.0 + next_rand(&mut self.rng) * (ARENA - 50.0);
            }
            let h = &mut self.hawks[k];
            let (dx, dy) = (h.tx - h.x, h.ty - h.y);
            let d = dx.hypot(dy).max(1e-4);
            let (wx, wy) = (dx / d * HAWK_SPEED, dy / d * HAWK_SPEED);
            let (sx, sy) = (wx - h.vx, wy - h.vy);
            let s = sx.hypot(sy).max(1e-4);
            let turn = (HAWK_TURN * DT).min(s);
            h.vx += sx / s * turn;
            h.vy += sy / s * turn;
            h.x = (h.x + h.vx * DT).clamp(1.0, ARENA - 1.0);
            h.y = (h.y + h.vy * DT).clamp(1.0, ARENA - 1.0);
            if h.cooldown > 0 {
                h.cooldown -= 1;
            } else if prey.is_some_and(|(_, pd)| pd < CATCH) {
                h.cooldown = CATCH_COOLDOWN;
                let (sx, sy) = (h.x, h.y);
                let mut left = strike;
                for i in 0..self.px.len() {
                    if left == 0 {
                        break;
                    }
                    if self.alive[i] && dist(sx, sy, self.px[i], self.py[i]) < CATCH {
                        self.alive[i] = false;
                        self.live -= 1;
                        self.eaten += 1;
                        left -= 1;
                    }
                }
            }
        }
    }

    /// Creatures that count inside a shrine (cranes only with their partner in too),
    /// and how well the fireflies among them flash together.
    #[must_use]
    pub fn census(&self, s: usize) -> (usize, f32) {
        let sh = self.level.shrines[s];
        let inside = |i: usize| self.alive[i] && dist(self.px[i], self.py[i], sh.x, sh.y) < sh.r;
        let (mut n, mut cs, mut sn) = (0usize, 0.0f32, 0.0f32);
        for i in 0..self.px.len() {
            if !inside(i) {
                continue;
            }
            if self.level.season == Season::Winter {
                let p = i ^ 1;
                if p >= self.px.len() || !inside(p) {
                    continue;
                }
            }
            n += 1;
            if self.level.season == Season::Summer {
                cs += (TAU * self.phase[i]).cos();
                sn += (TAU * self.phase[i]).sin();
            }
        }
        let sync = if n == 0 { 0.0 } else { cs.hypot(sn) / n as f32 };
        (n, sync)
    }

    fn judge(&mut self) {
        let needed = self.needed();
        for s in 0..self.level.shrines.len() {
            if self.awake[s] {
                continue;
            }
            let (n, sync) = self.census(s);
            let ok = n >= needed && (self.level.season != Season::Summer || sync >= SYNC_NEEDED);
            if ok {
                self.hold[s] += 1;
                if self.hold[s] >= WAKE_STEPS {
                    self.awake[s] = true;
                }
            } else {
                self.hold[s] = self.hold[s].saturating_sub(2);
            }
        }
        if self.awake.iter().all(|a| *a) {
            self.won = true;
        } else if self.tick >= self.level.time_limit || self.live < needed {
            self.lost = true;
        }
    }

    /// Mean position of the living creatures.
    #[must_use]
    pub fn centroid(&self) -> (f32, f32) {
        let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
        for i in 0..self.px.len() {
            if self.alive[i] {
                sx += self.px[i];
                sy += self.py[i];
                n += 1.0;
            }
        }
        if n < 0.5 {
            self.level.start
        } else {
            (sx / n, sy / n)
        }
    }

    /// Share of the living creatures within `r` of a point.
    #[must_use]
    pub fn near(&self, x: f32, y: f32, r: f32) -> f32 {
        let k = (0..self.px.len())
            .filter(|&i| self.alive[i] && dist(self.px[i], self.py[i], x, y) < r)
            .count();
        k as f32 / self.live.max(1) as f32
    }
}

/// The next point a lantern should be set: `hop` metres further along `route` than
/// the point of the route nearest `from`.
fn ahead(route: &[(f32, f32)], from: (f32, f32), hop: f32) -> (f32, f32) {
    // arc position of the closest point on the route
    let (mut best, mut best_s, mut s0) = (f32::MAX, 0.0, 0.0);
    for w in route.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = dist(a.0, a.1, b.0, b.1);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = if len < 1e-4 {
            0.0
        } else {
            (((from.0 - a.0) * dx + (from.1 - a.1) * dy) / (len * len)).clamp(0.0, 1.0)
        };
        let d = dist(from.0, from.1, a.0 + dx * t, a.1 + dy * t);
        if d < best {
            best = d;
            best_s = s0 + t * len;
        }
        s0 += len;
    }
    let mut want = best_s + hop;
    for w in route.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = dist(a.0, a.1, b.0, b.1);
        if want <= len {
            let t = if len < 1e-4 { 0.0 } else { want / len };
            return (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        }
        want -= len;
    }
    route.last().copied().unwrap_or(from)
}

/// A scripted spirit: walks one lantern along the way to each shrine in turn, setting
/// it a hop further whenever the creatures have gathered round it, and finally inside
/// the shrine. In autumn it sets an oni mask between the flock and a closing hawk; in
/// winter it sets a wind charm behind the cranes, blowing them towards the lantern.
#[must_use]
pub fn autopilot(g: &Garden) -> Order {
    let Some(s) = g.awake.iter().position(|a| !*a) else {
        return Order::None;
    };
    let shrine = g.level.shrines[s];
    let route = &g.level.routes[s];
    let lantern = g.charms.iter().position(|c| c.kind == CharmKind::Lantern);
    let (cx, cy) = g.centroid();
    let hop = if g.level.season == Season::Spring {
        28.0
    } else {
        34.0
    };
    let gathered = match g.level.season {
        Season::Spring => 0.55,
        Season::Winter => 0.6,
        _ => 0.5,
    };
    let Some(li) = lantern else {
        let (x, y) = ahead(route, route[0], hop);
        return Order::Place(Charm {
            kind: CharmKind::Lantern,
            x,
            y,
            dir: (1.0, 0.0),
        });
    };
    let l = g.charms[li];
    let at_shrine = dist(l.x, l.y, shrine.x, shrine.y) < 1.0;
    // autumn: an oni mask between the flock and the nearest hawk closing in
    if g.level.hawks > 0 && g.tick.is_multiple_of(20) {
        if let Some(h) = g
            .hawks
            .iter()
            .map(|h| (h.x, h.y, dist(h.x, h.y, cx, cy)))
            .filter(|h| h.2 < 110.0)
            .min_by(|a, b| a.2.total_cmp(&b.2))
        {
            let k = (h.2 * 0.5).min(45.0) / h.2.max(1e-3);
            let (fx, fy) = (cx + (h.0 - cx) * k, cy + (h.1 - cy) * k);
            let mask = Charm {
                kind: CharmKind::Fear,
                x: fx,
                y: fy,
                dir: (1.0, 0.0),
            };
            return match g.charms.iter().position(|c| c.kind == CharmKind::Fear) {
                Some(fi) => Order::Move(fi, fx, fy, (1.0, 0.0)),
                None => Order::Place(mask),
            };
        }
    }
    // winter: a wind charm behind the cranes, blowing towards the lantern
    if g.level.gust != (0.0, 0.0) && g.tick % 60 == 30 {
        let (dx, dy) = (l.x - cx, l.y - cy);
        let d = dx.hypot(dy);
        if d > 12.0 {
            let dir = (dx / d, dy / d);
            let (wx, wy) = (cx - dir.0 * 25.0, cy - dir.1 * 25.0);
            return match g.charms.iter().position(|c| c.kind == CharmKind::Wind) {
                Some(wi) => Order::Move(wi, wx, wy, dir),
                None => Order::Place(Charm {
                    kind: CharmKind::Wind,
                    x: wx,
                    y: wy,
                    dir,
                }),
            };
        }
    }
    if at_shrine {
        return Order::None;
    }
    if g.near(l.x, l.y, 26.0) >= gathered {
        let near_end = dist(l.x, l.y, shrine.x, shrine.y) <= hop + 2.0;
        let (x, y) = if near_end {
            (shrine.x, shrine.y)
        } else {
            ahead(route, (l.x, l.y), hop)
        };
        return Order::Move(li, x, y, (1.0, 0.0));
    }
    Order::None
}

/// The careless spirit: one lantern straight into each shrine in turn, nothing else.
#[must_use]
pub fn naive(g: &Garden) -> Order {
    let Some(s) = g.awake.iter().position(|a| !*a) else {
        return Order::None;
    };
    let sh = g.level.shrines[s];
    match g.charms.first() {
        None => Order::Place(Charm {
            kind: CharmKind::Lantern,
            x: sh.x,
            y: sh.y,
            dir: (1.0, 0.0),
        }),
        Some(c) if dist(c.x, c.y, sh.x, sh.y) > 1.0 => Order::Move(0, sh.x, sh.y, (1.0, 0.0)),
        Some(_) => Order::None,
    }
}

/// Splitmix64, for the level generator.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / 16_777_216.0
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.unit() * (hi - lo)
    }
}

/// Valleys per season.
pub const PER_SEASON: usize = 4;

/// Names of the valleys, season by season.
pub const NAMES: [[&str; PER_SEASON]; 4] = [
    ["Mossy Ford", "Sakura Bend", "Three Weirs", "The Long Pond"],
    [
        "Paddy Lights",
        "Frog Chorus",
        "Lantern Terraces",
        "Milky Way Field",
    ],
    ["Maple Gate", "Red Hollow", "Persimmon Hill", "Hawk Ridge"],
    ["First Snow", "Frozen Marsh", "Crane Dance", "Long Night"],
];

/// Generator seeds, season by season, from the ignored `survey` test.
pub const SEEDS: [[u64; PER_SEASON]; 4] = [
    [1003, 1103, 1202, 1301],
    [2003, 2101, 2201, 2301],
    [3008, 3101, 3202, 3301],
    [4002, 4101, 4201, 4301],
];

/// Build one valley: season, its place in the season (0 to 3, harder later) and seed.
#[must_use]
pub fn generate(season: Season, idx: usize, seed: u64, name: &'static str) -> Level {
    let mut r = Rng(seed ^ ((idx as u64 + 1) << 32) ^ ((season as u64) << 48));
    let shrines_n = [1, 2, 2, 3][idx.min(3)];
    let start = (r.range(35.0, 70.0), r.range(35.0, 265.0));
    let mut shrines: Vec<Disc> = Vec::new();
    let mut routes: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut from = start;
    let mut heading = if start.1 > 150.0 { -0.3 } else { 0.3 };
    let mut guard = 0u32;
    while shrines.len() < shrines_n && guard < 4000 {
        guard += 1;
        if guard.is_multiple_of(200) {
            // a dead end: start the walk again
            shrines.clear();
            routes.clear();
            from = start;
            heading = if start.1 > 150.0 { -0.3 } else { 0.3 };
        }
        let len = r.range(105.0, 145.0);
        let turn = heading + r.range(-1.1, 1.1);
        let (x, y) = (from.0 + turn.cos() * len, from.1 + turn.sin() * len);
        if !(38.0..=262.0).contains(&x) || !(38.0..=262.0).contains(&y) {
            continue;
        }
        if dist(x, y, start.0, start.1) < 90.0
            || shrines.iter().any(|s| dist(x, y, s.x, s.y) < 95.0)
        {
            continue;
        }
        // the way bends twice between the ends
        let mut route = vec![from];
        for k in 1..3 {
            let t = k as f32 / 3.0;
            let (bx, by) = (from.0 + (x - from.0) * t, from.1 + (y - from.1) * t);
            let (nx, ny) = (-(y - from.1) / len, (x - from.0) / len);
            let off = r.range(-26.0, 26.0);
            route.push((
                (bx + nx * off).clamp(20.0, ARENA - 20.0),
                (by + ny * off).clamp(20.0, ARENA - 20.0),
            ));
        }
        route.push((x, y));
        routes.push(route);
        shrines.push(Disc {
            x,
            y,
            r: SHRINE_RADIUS,
        });
        heading = turn;
        from = (x, y);
    }
    let tree_n = [26, 34, 42, 50][idx.min(3)];
    let mut trees: Vec<Disc> = Vec::new();
    let mut tries = 0;
    while trees.len() < tree_n && tries < 6000 {
        tries += 1;
        let rad = r.range(3.5, 8.0);
        let (x, y) = (r.range(15.0, ARENA - 15.0), r.range(15.0, ARENA - 15.0));
        let clear = 15.0 + rad;
        if dist(x, y, start.0, start.1) < 30.0 + rad
            || shrines
                .iter()
                .any(|s| dist(x, y, s.x, s.y) < s.r + 12.0 + rad)
            || routes
                .iter()
                .any(|rt| rt.windows(2).any(|w| seg_dist(x, y, w[0], w[1]) < clear))
            || trees.iter().any(|t| dist(x, y, t.x, t.y) < t.r + rad + 6.0)
        {
            continue;
        }
        // some trees stand right beside the way, so the straight line is blocked
        trees.push(Disc { x, y, r: rad });
    }
    // a few trees on the straight lines between shrines, where the way bends away
    let mut a = start;
    for (s, rt) in shrines.iter().zip(&routes) {
        for k in 1..4 {
            let t = k as f32 / 4.0;
            let (x, y) = (a.0 + (s.x - a.0) * t, a.1 + (s.y - a.1) * t);
            if rt.windows(2).all(|w| seg_dist(x, y, w[0], w[1]) > 14.0)
                && trees.iter().all(|o| dist(x, y, o.x, o.y) > o.r + 10.0)
            {
                trees.push(Disc { x, y, r: 6.0 });
            }
        }
        a = (s.x, s.y);
    }
    let gust = if season == Season::Winter {
        let g = [0.0, 3.0, 4.5, 6.0][idx.min(3)];
        let ang = r.range(0.0, TAU);
        (ang.cos() * g, ang.sin() * g)
    } else {
        (0.0, 0.0)
    };
    Level {
        name,
        season,
        seed,
        start,
        trees,
        shrines,
        routes,
        water: season == Season::Spring,
        hawks: if season == Season::Autumn {
            [0, 1, 2, 3][idx.min(3)]
        } else {
            0
        },
        gust,
        max_charms: 3,
        time_limit: 60 * 150,
    }
}

/// The sixteen valleys of the campaign, season by season.
#[must_use]
pub fn levels() -> Vec<Level> {
    let mut out = Vec::new();
    for (si, season) in Season::ALL.iter().enumerate() {
        for k in 0..PER_SEASON {
            out.push(generate(*season, k, SEEDS[si][k], NAMES[si][k]));
        }
    }
    out
}

/// Play a level with a policy until it ends; returns the final garden.
pub fn play(level: Level, count: Option<usize>, policy: fn(&Garden) -> Order) -> Garden {
    let mut g = match count {
        Some(n) => Garden::with_count(level, n),
        None => Garden::new(level),
    };
    while !g.won && !g.lost {
        let o = policy(&g);
        g.step(o);
    }
    g
}

/// Does a level make a good puzzle: the autopilot wakes every shrine with the full
/// number of creatures, and the careless spirit does not.
#[must_use]
pub fn accept(level: &Level) -> Option<u32> {
    let a = play(level.clone(), None, autopilot);
    if !a.won {
        return None;
    }
    let n = play(level.clone(), None, naive);
    if n.won {
        return None;
    }
    Some(a.tick)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quick(season: Season) -> Level {
        generate(season, 1, 11, "test")
    }

    #[test]
    fn generator_is_deterministic_and_shrines_are_apart() {
        for s in Season::ALL {
            let a = generate(s, 3, 5, "a");
            let b = generate(s, 3, 5, "a");
            assert_eq!(a, b);
            assert_eq!(a.shrines.len(), 3);
            for (i, p) in a.shrines.iter().enumerate() {
                for q in &a.shrines[i + 1..] {
                    assert!(dist(p.x, p.y, q.x, q.y) >= 95.0);
                }
            }
        }
    }

    #[test]
    fn same_seed_same_valley_bit_for_bit() {
        for s in Season::ALL {
            let mut a = Garden::with_count(quick(s), 3500);
            let mut b = Garden::with_count(quick(s), 3500);
            for _ in 0..400 {
                let (oa, ob) = (autopilot(&a), autopilot(&b));
                a.step(oa);
                b.step(ob);
            }
            let same =
                |x: &[f32], y: &[f32]| x.iter().zip(y).all(|(p, q)| p.to_bits() == q.to_bits());
            assert!(same(&a.px, &b.px) && same(&a.vy, &b.vy) && same(&a.phase, &b.phase));
        }
    }

    #[test]
    fn koi_never_leave_the_water() {
        let mut g = Garden::with_count(quick(Season::Spring), 600);
        for _ in 0..1500 {
            let o = autopilot(&g);
            g.step(o);
        }
        for i in 0..g.px.len() {
            assert!(g.wet(g.px[i], g.py[i]), "koi {i} on land");
        }
    }

    #[test]
    fn a_lantern_brings_fireflies_into_step() {
        let mut level = quick(Season::Summer);
        level.trees.clear();
        let mut g = Garden::with_count(level.clone(), 800);
        let (x, y) = level.start;
        g.step(Order::Place(Charm {
            kind: CharmKind::Lantern,
            x,
            y,
            dir: (1.0, 0.0),
        }));
        let order = |g: &Garden| {
            let (mut cs, mut sn) = (0.0f32, 0.0f32);
            for p in &g.phase {
                cs += (TAU * p).cos();
                sn += (TAU * p).sin();
            }
            cs.hypot(sn) / g.phase.len() as f32
        };
        let before = order(&g);
        for _ in 0..900 {
            g.step(Order::None);
        }
        let after = order(&g);
        assert!(
            after > 0.8 && after > before + 0.3,
            "sync {before} -> {after}"
        );
    }

    #[test]
    fn cranes_count_only_in_pairs() {
        let mut level = quick(Season::Winter);
        level.gust = (0.0, 0.0);
        let mut g = Garden::with_count(level, 4);
        let s = g.level.shrines[0];
        // one crane of each pair inside
        g.px = vec![s.x, s.x + 60.0, s.x + 1.0, s.x + 60.0];
        g.py = vec![s.y; 4];
        assert_eq!(g.census(0).0, 0);
        g.px[1] = s.x + 2.0;
        assert_eq!(g.census(0).0, 2);
    }

    #[test]
    fn an_oni_mask_keeps_hawks_off() {
        let mut level = generate(Season::Autumn, 3, 9, "t");
        level.trees.clear();
        let mut g = Garden::with_count(level, 1500);
        let (x, y) = g.level.start;
        g.step(Order::Place(Charm {
            kind: CharmKind::Fear,
            x,
            y,
            dir: (1.0, 0.0),
        }));
        for _ in 0..600 {
            g.step(Order::None);
        }
        for h in &g.hawks {
            assert!(dist(h.x, h.y, x, y) > 30.0, "hawk at the mask: {h:?}");
        }
    }

    #[test]
    fn the_charm_limit_holds() {
        let mut g = Garden::with_count(quick(Season::Autumn), 100);
        for k in 0..6 {
            g.step(Order::Place(Charm {
                kind: CharmKind::Lantern,
                x: 50.0 + k as f32 * 10.0,
                y: 50.0,
                dir: (1.0, 0.0),
            }));
        }
        assert_eq!(g.charms.len(), 3);
    }

    #[test]
    #[ignore = "campaign check at full size, several minutes"]
    fn every_valley_is_woken_by_the_autopilot_and_not_by_the_careless_spirit() {
        for level in levels() {
            let name = level.name;
            assert!(
                accept(&level).is_some(),
                "{name} fails the acceptance check"
            );
        }
    }

    /// `cargo test -p gamecraft-sim --release kodama::tests::survey -- --ignored --nocapture`
    #[test]
    #[ignore = "search tool, prints seeds"]
    fn survey() {
        let mut all = Vec::new();
        for (si, season) in Season::ALL.iter().enumerate() {
            let mut found = Vec::new();
            for k in 0..PER_SEASON {
                let mut seed = (si as u64 + 1) * 1000 + k as u64 * 100;
                let mut tried = 0;
                loop {
                    seed += 1;
                    tried += 1;
                    let level = generate(*season, k, seed, NAMES[si][k]);
                    if level.shrines.len() < [1, 2, 2, 3][k] {
                        continue;
                    }
                    let a = play(level.clone(), None, autopilot);
                    let n = play(level.clone(), None, naive);
                    println!(
                        "{} {} seed {seed}: autopilot {} in {} (eaten {}), careless {} in {}",
                        season.name(),
                        NAMES[si][k],
                        a.won,
                        a.tick,
                        a.stats().eaten,
                        n.won,
                        n.tick
                    );
                    if a.won && !n.won {
                        found.push(seed);
                        break;
                    }
                    if tried > 25 {
                        found.push(0);
                        break;
                    }
                }
            }
            println!("{}: {found:?}", season.name());
            all.push(found);
        }
        println!("SEEDS {all:?}");
    }
}
