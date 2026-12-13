//! Nachtzug: run a night of trains across a single-track network.
//!
//! The network is a graph of nodes (stations and plain line points) joined by
//! track sections. A single-track section holds one train at a time, in either
//! direction; a double-track section has one lane per direction. A node holds as
//! many trains as it has tracks: stations have platforms, a plain line point holds
//! one train, and a **passing loop** built there holds one more.
//!
//! Before the night starts the player builds passing loops on line points, within a
//! budget. Then a fixed dispatcher runs the timetable: every minute, trains in
//! priority order (night expresses, then regional trains, then freight) move on if
//! the next section is free and a track is free at the next node, which they
//! reserve before they leave. A night is lost when a train arrives later than its
//! slack allows, or when trains block each other for good. The solver finds the
//! fewest loops that get every train in on time: the level's par.
//!
//! Time is whole minutes from 22:00, so every night replays exactly.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines
)]

use std::collections::BinaryHeap;

/// Minutes a train stands at a station where it stops.
pub const DWELL: u32 = 2;
/// Minutes without any train moving (while some wait for a section) that count as
/// trains blocking each other for good.
pub const STALL_LIMIT: u32 = 60;

/// Kind of track section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Plain line.
    Plain,
    /// Snow: everything runs at half speed.
    Snow,
    /// A train ferry across a lake: one train at a time, slow.
    Ferry,
}

/// A station or a plain point on the line.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Name (stations) or the line it lies on (points).
    pub name: String,
    /// Map x (east).
    pub x: f32,
    /// Map y (south).
    pub y: f32,
    /// A station (trains may stop and terminate here).
    pub station: bool,
    /// Tracks: trains that can stand here at once.
    pub cap: u8,
}

/// A track section between two nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    /// One end.
    pub a: usize,
    /// Other end.
    pub b: usize,
    /// Minutes for a regional train.
    pub len: u32,
    /// Two tracks, one per direction.
    pub double: bool,
    /// Plain, snow or ferry.
    pub kind: Kind,
}

/// Train classes, in priority order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    /// Night express: fast, little slack, stops only at big stations.
    Express,
    /// Regional train: stops everywhere.
    Regio,
    /// Freight: slow, stops nowhere, lots of slack.
    Freight,
}

impl Class {
    /// Minutes for a section a regional train runs in `len`.
    #[must_use]
    pub fn travel(self, e: &Edge) -> u32 {
        if e.kind == Kind::Ferry {
            return e.len.max(1);
        }
        let base = if e.kind == Kind::Snow {
            e.len * 2
        } else {
            e.len
        };
        match self {
            Self::Express => (base * 4).div_ceil(5),
            Self::Regio => base,
            Self::Freight => (base * 7).div_ceil(5),
        }
        .max(1)
    }

    /// Minutes a train may arrive after its timetable.
    #[must_use]
    pub const fn slack(self) -> u32 {
        match self {
            Self::Express => 4,
            Self::Regio => 10,
            Self::Freight => 25,
        }
    }

    /// Display name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Express => "night express",
            Self::Regio => "regional",
            Self::Freight => "freight",
        }
    }
}

/// One train's timetable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// Train name, like "NJ 466 Wien - Zuerich".
    pub name: String,
    /// Class.
    pub class: Class,
    /// Nodes it runs through, origin first.
    pub path: Vec<usize>,
    /// Edges between them (`path.len() - 1`).
    pub edges: Vec<usize>,
    /// Stops (by path index; origin and terminus always).
    pub stops: Vec<bool>,
    /// Minute it leaves its origin.
    pub depart: u32,
    /// Timetabled arrival at each path node.
    pub sched: Vec<u32>,
}

impl Service {
    /// Timetabled departure from path node `i`.
    #[must_use]
    pub fn departure(&self, i: usize) -> u32 {
        if i == 0 {
            self.depart
        } else if self.stops[i] {
            self.sched[i] + DWELL
        } else {
            self.sched[i]
        }
    }

    /// Latest arrival at the terminus that still counts as on time.
    #[must_use]
    pub fn due(&self) -> u32 {
        self.sched.last().copied().unwrap_or(0) + self.class.slack()
    }
}

/// A network of nodes and sections.
#[derive(Debug, Clone, PartialEq)]
pub struct Net {
    /// Nodes.
    pub nodes: Vec<Node>,
    /// Sections.
    pub edges: Vec<Edge>,
}

impl Net {
    fn other(&self, e: usize, n: usize) -> usize {
        let ed = self.edges[e];
        if ed.a == n {
            ed.b
        } else {
            ed.a
        }
    }

    /// Fastest path (for a class) between two nodes: (nodes, edges).
    #[must_use]
    pub fn route(&self, from: usize, to: usize, class: Class) -> Option<(Vec<usize>, Vec<usize>)> {
        let n = self.nodes.len();
        let mut best = vec![u32::MAX; n];
        let mut via: Vec<Option<(usize, usize)>> = vec![None; n];
        let mut heap = BinaryHeap::new();
        best[from] = 0;
        heap.push(std::cmp::Reverse((0u32, from)));
        while let Some(std::cmp::Reverse((d, u))) = heap.pop() {
            if d > best[u] {
                continue;
            }
            if u == to {
                break;
            }
            for (ei, e) in self.edges.iter().enumerate() {
                if e.a != u && e.b != u {
                    continue;
                }
                let v = self.other(ei, u);
                let nd = d + class.travel(e);
                if nd < best[v] {
                    best[v] = nd;
                    via[v] = Some((u, ei));
                    heap.push(std::cmp::Reverse((nd, v)));
                }
            }
        }
        if best[to] == u32::MAX {
            return None;
        }
        let (mut nodes, mut edges) = (vec![to], Vec::new());
        let mut cur = to;
        while let Some((p, e)) = via[cur] {
            nodes.push(p);
            edges.push(e);
            cur = p;
        }
        nodes.reverse();
        edges.reverse();
        Some((nodes, edges))
    }

    /// Build a timetabled service along the fastest route.
    #[must_use]
    pub fn service(
        &self,
        name: String,
        class: Class,
        from: usize,
        to: usize,
        depart: u32,
    ) -> Option<Service> {
        let (path, edges) = self.route(from, to, class)?;
        let stops: Vec<bool> = path
            .iter()
            .enumerate()
            .map(|(i, &n)| {
                let node = &self.nodes[n];
                i == 0
                    || i == path.len() - 1
                    || (node.station
                        && match class {
                            Class::Express => node.cap >= 4,
                            Class::Regio => true,
                            Class::Freight => false,
                        })
            })
            .collect();
        let mut sched = vec![depart];
        let mut t = depart;
        for (i, &e) in edges.iter().enumerate() {
            if i > 0 && stops[i] {
                t += DWELL;
            }
            t += class.travel(&self.edges[e]);
            sched.push(t);
        }
        Some(Service {
            name,
            class,
            path,
            edges,
            stops,
            depart,
            sched,
        })
    }
}

/// A level: a network, its timetable and the loop budget.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    /// Name of the night.
    pub name: &'static str,
    /// Chapter (0 to 4).
    pub chapter: usize,
    /// Generator seed.
    pub seed: u64,
    /// The network.
    pub net: Net,
    /// The trains.
    pub services: Vec<Service>,
    /// Line points where a loop may be built.
    pub sites: Vec<usize>,
    /// Loops that may be built.
    pub budget: usize,
}

/// Where a train is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pos {
    /// Not yet at its origin (before departure, or the origin was full).
    Waiting,
    /// Standing at path node `i` since minute `since`.
    At {
        /// Path index.
        i: usize,
        /// Minute it arrived.
        since: u32,
    },
    /// On the section after path node `i`, `done` of `travel` minutes run.
    On {
        /// Path index of the node it left.
        i: usize,
        /// Minutes run.
        done: u32,
        /// Minutes the section takes.
        travel: u32,
    },
    /// Arrived at its terminus at this minute.
    Arrived(u32),
}

/// How a night ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Still running.
    Running,
    /// Every train in on time.
    Won,
    /// This train is late.
    Late(usize),
    /// Trains block each other for good.
    Blocked,
}

/// A night in progress.
#[derive(Debug, Clone)]
pub struct Night {
    /// The level.
    pub level: Level,
    /// Loops built, by node.
    pub loops: Vec<bool>,
    /// Each train's position.
    pub pos: Vec<Pos>,
    /// Minutes since 22:00.
    pub minute: u32,
    /// How it ends (so far).
    pub outcome: Outcome,
    /// Minutes each train has waited beyond its timetable so far.
    pub delay: Vec<u32>,
    edge_lane: Vec<[Option<usize>; 2]>,
    node_load: Vec<u8>,
    stall: u32,
}

impl Night {
    /// Prepare the night with the loops built.
    #[must_use]
    pub fn new(level: Level, loops: &[usize]) -> Self {
        let n = level.net.nodes.len();
        let mut built = vec![false; n];
        for &l in loops {
            if l < n && level.sites.contains(&l) {
                built[l] = true;
            }
        }
        let trains = level.services.len();
        let edges = level.net.edges.len();
        Self {
            loops: built,
            pos: vec![Pos::Waiting; trains],
            minute: 0,
            outcome: Outcome::Running,
            delay: vec![0; trains],
            edge_lane: vec![[None, None]; edges],
            node_load: vec![0; n],
            stall: 0,
            level,
        }
    }

    /// Tracks at a node (with a loop built there).
    #[must_use]
    pub fn cap(&self, n: usize) -> u8 {
        self.level.net.nodes[n].cap + u8::from(self.loops[n])
    }

    /// Trains standing at or heading for a node.
    #[must_use]
    pub fn load(&self, n: usize) -> u8 {
        self.node_load[n]
    }

    /// The train holding a section (lane 0: from `a` to `b`, lane 1: back), if any.
    #[must_use]
    pub fn holder(&self, e: usize, lane: usize) -> Option<usize> {
        self.edge_lane[e][lane]
    }

    fn lane(&self, e: usize, from: usize) -> usize {
        let ed = self.level.net.edges[e];
        usize::from(ed.double && ed.a != from)
    }

    fn section_free(&self, e: usize, from: usize) -> bool {
        let ed = self.level.net.edges[e];
        if ed.double {
            self.edge_lane[e][self.lane(e, from)].is_none()
        } else {
            self.edge_lane[e][0].is_none()
        }
    }

    /// Try to send a standing train on to its next section; true when it left.
    fn try_leave(&mut self, t: usize, i: usize, since: u32, now: u32) -> Option<bool> {
        let svc = &self.level.services[t];
        let ready = now >= svc.departure(i) && (i == 0 || !svc.stops[i] || now >= since + DWELL);
        if !ready {
            return None;
        }
        let here = svc.path[i];
        let e = svc.edges[i];
        let next = svc.path[i + 1];
        let terminus = i + 1 == svc.path.len() - 1;
        let room = terminus || self.node_load[next] < self.cap(next);
        if !(self.section_free(e, here) && room) {
            return Some(false);
        }
        let travel = svc.class.travel(&self.level.net.edges[e]);
        let lane = self.lane(e, here);
        self.edge_lane[e][lane] = Some(t);
        self.node_load[here] -= 1;
        if !terminus {
            self.node_load[next] += 1;
        }
        self.pos[t] = Pos::On { i, done: 0, travel };
        Some(true)
    }

    /// Advance one minute.
    pub fn step(&mut self) {
        if self.outcome != Outcome::Running {
            return;
        }
        let mut order: Vec<usize> = (0..self.pos.len()).collect();
        order.sort_by_key(|&t| {
            (
                self.level.services[t].class,
                self.level.services[t].depart,
                t,
            )
        });
        let mut moved = false;
        let mut blocked = false;
        let now = self.minute;
        // first everything already running moves on, then standing trains try to leave
        for &t in &order {
            if let Pos::On { i, done, travel } = self.pos[t] {
                let done = done + 1;
                if done < travel {
                    self.pos[t] = Pos::On { i, done, travel };
                    continue;
                }
                let svc = &self.level.services[t];
                let e = svc.edges[i];
                let lane = self.lane(e, svc.path[i]);
                self.edge_lane[e][lane] = None;
                moved = true;
                self.pos[t] = if i + 1 == svc.path.len() - 1 {
                    Pos::Arrived(now)
                } else {
                    Pos::At {
                        i: i + 1,
                        since: now,
                    }
                };
            }
        }
        for &t in &order {
            let svc_depart = self.level.services[t].depart;
            if self.pos[t] == Pos::Waiting && now >= svc_depart {
                let o = self.level.services[t].path[0];
                if self.node_load[o] < self.cap(o) {
                    self.node_load[o] += 1;
                    self.pos[t] = Pos::At { i: 0, since: now };
                    moved = true;
                } else {
                    blocked = true;
                    self.delay[t] += 1;
                }
            }
            if let Pos::At { i, since } = self.pos[t] {
                match self.try_leave(t, i, since, now) {
                    Some(true) => moved = true,
                    Some(false) => {
                        blocked = true;
                        self.delay[t] += 1;
                    }
                    None => {}
                }
            }
        }
        self.minute += 1;
        self.judge(moved, blocked);
    }
    fn judge(&mut self, moved: bool, blocked: bool) {
        let mut all = true;
        for t in 0..self.pos.len() {
            let due = self.level.services[t].due();
            let late = if let Pos::Arrived(m) = self.pos[t] {
                m > due
            } else {
                all = false;
                self.minute > due
            };
            if late {
                self.outcome = Outcome::Late(t);
                return;
            }
        }
        if all {
            self.outcome = Outcome::Won;
            return;
        }
        if blocked && !moved {
            self.stall += 1;
            if self.stall >= STALL_LIMIT {
                self.outcome = Outcome::Blocked;
            }
        } else {
            self.stall = 0;
        }
    }

    /// Run to the end and report how it went.
    pub fn run(&mut self) -> Outcome {
        while self.outcome == Outcome::Running {
            self.step();
        }
        self.outcome
    }

    /// Where a train is on the map (x, y) and its heading, for drawing; `frac` is
    /// how far into the current minute.
    #[must_use]
    pub fn place(&self, t: usize, frac: f32) -> Option<(f32, f32, f32)> {
        if t >= self.pos.len() {
            return None;
        }
        let svc = &self.level.services[t];
        let nodes = &self.level.net.nodes;
        match self.pos[t] {
            Pos::Waiting | Pos::Arrived(_) => None,
            Pos::At { i, .. } => {
                let n = &nodes[svc.path[i]];
                let m = &nodes[svc.path[(i + 1).min(svc.path.len() - 1)]];
                let p = &nodes[svc.path[i.saturating_sub(1)]];
                let (dx, dy) = if i + 1 < svc.path.len() {
                    (m.x - n.x, m.y - n.y)
                } else {
                    (n.x - p.x, n.y - p.y)
                };
                Some((n.x, n.y, dy.atan2(dx)))
            }
            Pos::On { i, done, travel } => {
                let a = &nodes[svc.path[i]];
                let b = &nodes[svc.path[i + 1]];
                let k = ((done as f32 + frac) / travel as f32).clamp(0.0, 1.0);
                Some((
                    a.x + (b.x - a.x) * k,
                    a.y + (b.y - a.y) * k,
                    (b.y - a.y).atan2(b.x - a.x),
                ))
            }
        }
    }
}

/// Does this set of loops get every train in on time?
#[must_use]
pub fn works(level: &Level, loops: &[usize]) -> bool {
    Night::new(level.clone(), loops).run() == Outcome::Won
}

fn combos(n: usize, k: usize, f: &mut dyn FnMut(&[usize]) -> bool) -> bool {
    fn rec(
        start: usize,
        n: usize,
        k: usize,
        cur: &mut Vec<usize>,
        f: &mut dyn FnMut(&[usize]) -> bool,
    ) -> bool {
        if cur.len() == k {
            return f(cur);
        }
        for i in start..n {
            if n - i < k - cur.len() {
                break;
            }
            cur.push(i);
            if rec(i + 1, n, k, cur, f) {
                return true;
            }
            cur.pop();
        }
        false
    }
    rec(0, n, k, &mut Vec::new(), f)
}

/// The fewest loops that win the night (and one such set), trying every set of up
/// to `max` sites in order of size.
#[must_use]
pub fn solve(level: &Level, max: usize) -> Option<Vec<usize>> {
    for k in 0..=max.min(level.sites.len()) {
        let mut found: Option<Vec<usize>> = None;
        combos(level.sites.len(), k, &mut |pick: &[usize]| {
            let loops: Vec<usize> = pick.iter().map(|&i| level.sites[i]).collect();
            if works(level, &loops) {
                found = Some(loops);
                true
            } else {
                false
            }
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Station of the stylised map: name, x, y, platforms.
type Place = (&'static str, f32, f32, u8);

const PLACES: [Place; 17] = [
    ("Wien", 90.0, 30.0, 4),
    ("St. Poelten", 77.0, 31.0, 2),
    ("Linz", 61.0, 27.0, 3),
    ("Salzburg", 45.0, 33.0, 4),
    ("Muenchen", 28.0, 28.0, 4),
    ("Innsbruck", 30.0, 47.0, 3),
    ("Feldkirch", 11.0, 49.0, 2),
    ("Bregenz", 9.0, 38.0, 2),
    ("Zuerich", -10.0, 43.0, 4),
    ("Graz", 80.0, 50.0, 3),
    ("Villach", 62.0, 60.0, 2),
    ("Ljubljana", 72.0, 71.0, 3),
    ("Bratislava", 101.0, 33.0, 3),
    ("Budapest", 122.0, 44.0, 4),
    ("Brno", 88.0, 15.0, 2),
    ("Praha", 66.0, 4.0, 4),
    ("Romanshorn", -2.0, 37.0, 2),
];

fn place(name: &str) -> usize {
    PLACES.iter().position(|p| p.0 == name).unwrap_or(0)
}

/// A line between two stations: kind, double track.
type Line = (&'static str, &'static str, Kind, bool);

const CHAPTER_LINES: [&[Line]; 5] = [
    &[
        ("Wien", "St. Poelten", Kind::Plain, false),
        ("St. Poelten", "Linz", Kind::Plain, false),
        ("Linz", "Salzburg", Kind::Plain, false),
    ],
    &[
        ("Wien", "Graz", Kind::Snow, false),
        ("Graz", "Villach", Kind::Plain, false),
        ("Villach", "Ljubljana", Kind::Snow, false),
        ("Wien", "St. Poelten", Kind::Plain, true),
    ],
    &[
        ("Salzburg", "Innsbruck", Kind::Plain, false),
        ("Innsbruck", "Feldkirch", Kind::Snow, false),
        ("Feldkirch", "Bregenz", Kind::Plain, false),
        ("Bregenz", "Romanshorn", Kind::Ferry, false),
        ("Romanshorn", "Zuerich", Kind::Plain, false),
        ("Salzburg", "Muenchen", Kind::Plain, true),
    ],
    &[
        ("Wien", "Bratislava", Kind::Plain, true),
        ("Bratislava", "Budapest", Kind::Plain, false),
        ("Wien", "Brno", Kind::Plain, false),
        ("Brno", "Praha", Kind::Plain, false),
        ("Linz", "Praha", Kind::Plain, false),
        ("Wien", "Linz", Kind::Plain, true),
    ],
    &[
        ("Wien", "St. Poelten", Kind::Plain, true),
        ("St. Poelten", "Linz", Kind::Plain, false),
        ("Linz", "Salzburg", Kind::Plain, false),
        ("Salzburg", "Muenchen", Kind::Plain, false),
        ("Salzburg", "Innsbruck", Kind::Snow, false),
        ("Innsbruck", "Feldkirch", Kind::Snow, false),
        ("Feldkirch", "Zuerich", Kind::Plain, false),
        ("Wien", "Graz", Kind::Snow, false),
        ("Graz", "Villach", Kind::Plain, false),
        ("Villach", "Salzburg", Kind::Plain, false),
        ("Wien", "Budapest", Kind::Plain, false),
        ("Wien", "Praha", Kind::Plain, false),
    ],
];

/// Chapter names.
pub const CHAPTERS: [&str; 5] = [
    "Westbahn",
    "Semmering",
    "Arlberg",
    "Donau",
    "Nachtzug Europa",
];

/// Night names, chapter by chapter.
pub const NAMES: [[&str; 4]; 5] = [
    [
        "First Night",
        "Two Ways West",
        "The Mail Train",
        "Westbahn Rush",
    ],
    [
        "Over the Pass",
        "Snow on the Semmering",
        "Karawanken",
        "Southern Night",
    ],
    [
        "To the Mountains",
        "Arlberg in Snow",
        "The Lake Ferry",
        "Swiss Connection",
    ],
    [
        "Danube Lights",
        "Three Capitals",
        "Moldau Express",
        "Junction Wien",
    ],
    [
        "Orient Night",
        "Alpine Night",
        "All Lines Open",
        "Nachtzug Europa",
    ],
];

/// Generator seeds, chapter by chapter, from the ignored `survey` test.
pub const SEEDS: [[u64; 4]; 5] = [
    [1003, 1101, 1201, 1302],
    [2002, 2114, 2235, 2328],
    [3001, 3105, 3236, 3432],
    [4005, 4134, 4227, 4325],
    [5034, 5241, 5203, 6076],
];

/// Splitmix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

/// The chapter's network: its stations, with every line cut into sections by plain
/// line points about every 7 map units.
#[must_use]
pub fn chapter_net(chapter: usize) -> Net {
    let lines = CHAPTER_LINES[chapter.min(4)];
    let mut nodes: Vec<Node> = Vec::new();
    let mut index: Vec<Option<usize>> = vec![None; PLACES.len()];
    let mut station = |nodes: &mut Vec<Node>, name: &str| -> usize {
        let p = place(name);
        if let Some(i) = index[p] {
            return i;
        }
        let (n, x, y, cap) = PLACES[p];
        nodes.push(Node {
            name: n.to_string(),
            x,
            y,
            station: true,
            cap,
        });
        index[p] = Some(nodes.len() - 1);
        nodes.len() - 1
    };
    let mut edges = Vec::new();
    for &(from, to, kind, double) in lines {
        let a = station(&mut nodes, from);
        let b = station(&mut nodes, to);
        let (ax, ay, bx, by) = (nodes[a].x, nodes[a].y, nodes[b].x, nodes[b].y);
        let d = (bx - ax).hypot(by - ay);
        let spacing = match chapter {
            0 => 4.5,
            4 => 10.0,
            _ => 7.0,
        };
        let parts = if kind == Kind::Ferry {
            1
        } else {
            ((d / spacing).round() as usize).max(2)
        };
        let mut prev = a;
        for k in 1..=parts {
            let next = if k == parts {
                b
            } else {
                let t = k as f32 / parts as f32;
                // a gentle bend so lines do not look ruled
                let bend = (t * std::f32::consts::PI).sin() * d * 0.06;
                let (nx, ny) = (-(by - ay) / d, (bx - ax) / d);
                nodes.push(Node {
                    name: format!("{from} - {to}"),
                    x: ax + (bx - ax) * t + nx * bend,
                    y: ay + (by - ay) * t + ny * bend,
                    station: false,
                    cap: if double { 2 } else { 1 },
                });
                nodes.len() - 1
            };
            let seg = d / parts as f32;
            let len = if kind == Kind::Ferry {
                40
            } else {
                (seg * 0.9).round().max(3.0) as u32
            };
            edges.push(Edge {
                a: prev,
                b: next,
                len,
                double,
                kind,
            });
            prev = next;
        }
    }
    Net { nodes, edges }
}

/// Build one night: chapter, its place in the chapter (0 to 3, more trains later)
/// and seed. The budget is set later from the solver ([`finish`]).
#[must_use]
pub fn generate(chapter: usize, idx: usize, seed: u64, name: &'static str) -> Level {
    let net = chapter_net(chapter);
    let mut r = Rng(seed ^ ((chapter as u64 + 1) << 40) ^ ((idx as u64 + 1) << 20));
    let stations: Vec<usize> = (0..net.nodes.len())
        .filter(|&n| net.nodes[n].station)
        .collect();
    let trains = 3 + idx * 2 + usize::from(chapter >= 3) * 2;
    let mut services = Vec::new();
    let mut guard = 0;
    while services.len() < trains && guard < 500 {
        guard += 1;
        let class = match services.len() % 3 {
            0 => Class::Express,
            1 => Class::Regio,
            _ => Class::Freight,
        };
        let a = stations[r.below(stations.len() as u64) as usize];
        let b = stations[r.below(stations.len() as u64) as usize];
        if a == b {
            continue;
        }
        let depart = match class {
            Class::Express => r.below(100),
            Class::Regio => r.below(150),
            Class::Freight => r.below(180),
        } as u32;
        let Some(s) = net.service(String::new(), class, a, b, depart) else {
            continue;
        };
        // long enough to matter, and not a copy of another train
        if s.edges.len() < 5
            || services
                .iter()
                .any(|o: &Service| o.path == s.path && o.depart.abs_diff(depart) < 10)
        {
            continue;
        }
        let number = match class {
            Class::Express => 400 + r.below(100),
            Class::Regio => 2000 + r.below(900),
            Class::Freight => 40_000 + r.below(9000),
        };
        let prefix = match class {
            Class::Express => "NJ",
            Class::Regio => "REX",
            Class::Freight => "G",
        };
        let name = format!(
            "{prefix} {number} {} - {}",
            net.nodes[a].name, net.nodes[b].name
        );
        services.push(Service { name, ..s });
    }
    // loops are offered only on single-track points that two or more trains pass
    let sites: Vec<usize> = (0..net.nodes.len())
        .filter(|&n| {
            !net.nodes[n].station
                && net
                    .edges
                    .iter()
                    .any(|e| (e.a == n || e.b == n) && !e.double && e.kind != Kind::Ferry)
                && services.iter().filter(|s| s.path.contains(&n)).count() >= 2
        })
        .collect();
    Level {
        name,
        chapter,
        seed,
        net,
        services,
        sites,
        budget: 0,
    }
}

/// Fill in a level's budget from the solver: par loops, plus one spare in a
/// chapter's first two nights. `None` when the level is no puzzle (no loops needed,
/// or unwinnable within six).
#[must_use]
pub fn finish(mut level: Level, idx: usize) -> Option<(Level, Vec<usize>)> {
    if works(&level, &[]) {
        return None;
    }
    let answer = solve(&level, 6)?;
    if answer.is_empty() {
        return None;
    }
    level.budget = answer.len() + usize::from(idx < 2);
    Some((level, answer))
}

/// The twenty nights with their solver answers, chapter by chapter.
#[must_use]
pub fn nights() -> Vec<(Level, Vec<usize>)> {
    let mut out = Vec::new();
    for c in 0..5 {
        for k in 0..4 {
            let level = generate(c, k, SEEDS[c][k], NAMES[c][k]);
            let pair = finish(level.clone(), k).unwrap_or((level, Vec::new()));
            out.push(pair);
        }
    }
    out
}

/// "22:47" for a minute of the night.
#[must_use]
pub fn clock(minute: u32) -> String {
    let m = (22 * 60 + minute) % (24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: usize, single: bool) -> Net {
        let mut nodes = vec![Node {
            name: "A".into(),
            x: 0.0,
            y: 0.0,
            station: true,
            cap: 2,
        }];
        for k in 1..points {
            nodes.push(Node {
                name: "p".into(),
                x: k as f32,
                y: 0.0,
                station: false,
                cap: if single { 1 } else { 2 },
            });
        }
        nodes.push(Node {
            name: "B".into(),
            x: points as f32,
            y: 0.0,
            station: true,
            cap: 2,
        });
        let edges = (0..points)
            .map(|k| Edge {
                a: k,
                b: k + 1,
                len: 5,
                double: !single,
                kind: Kind::Plain,
            })
            .collect();
        Net { nodes, edges }
    }

    fn head_on(points: usize, single: bool) -> Level {
        let net = line(points, single);
        let last = net.nodes.len() - 1;
        let services: Vec<Service> = [(0, last), (last, 0)]
            .iter()
            .filter_map(|&(a, b)| net.service("t".into(), Class::Regio, a, b, 0))
            .collect();
        assert_eq!(services.len(), 2);
        let sites = (1..last).collect();
        Level {
            name: "t",
            chapter: 0,
            seed: 0,
            net,
            services,
            sites,
            budget: 1,
        }
    }

    #[test]
    fn a_single_free_train_runs_exactly_to_its_timetable() {
        let mut lvl = head_on(4, true);
        lvl.services.truncate(1);
        let mut night = Night::new(lvl.clone(), &[]);
        assert_eq!(night.run(), Outcome::Won);
        assert_eq!(
            night.pos[0],
            Pos::Arrived(lvl.services[0].sched.last().copied().unwrap_or(0))
        );
    }

    #[test]
    fn two_trains_meeting_on_single_track_need_a_loop() {
        let lvl = head_on(4, true);
        assert_ne!(Night::new(lvl.clone(), &[]).run(), Outcome::Won);
        let answer = solve(&lvl, 2).unwrap_or_default();
        assert_eq!(answer.len(), 1);
        assert!(works(&lvl, &answer));
    }

    #[test]
    fn double_track_needs_no_loop() {
        let lvl = head_on(4, false);
        assert_eq!(Night::new(lvl, &[]).run(), Outcome::Won);
    }

    #[test]
    fn sections_hold_one_train_and_nodes_their_tracks() {
        let lvl = head_on(6, true);
        let mut night = Night::new(lvl, &[3]);
        while night.outcome == Outcome::Running {
            night.step();
            for e in 0..night.level.net.edges.len() {
                let on = (0..night.pos.len())
                    .filter(|&t| matches!(night.pos[t], Pos::On { i, .. } if night.level.services[t].edges[i] == e))
                    .count();
                assert!(on <= 1, "two trains on section {e}");
            }
            for n in 0..night.level.net.nodes.len() {
                assert!(night.load(n) <= night.cap(n));
            }
        }
    }

    #[test]
    fn the_chapter_networks_are_connected() {
        for c in 0..5 {
            let net = chapter_net(c);
            for n in 1..net.nodes.len() {
                assert!(
                    net.route(0, n, Class::Regio).is_some(),
                    "chapter {c} node {n} cut off"
                );
            }
        }
    }

    #[test]
    fn generator_is_deterministic() {
        assert_eq!(generate(2, 3, 9, "x"), generate(2, 3, 9, "x"));
    }

    #[test]
    fn clock_runs_past_midnight() {
        assert_eq!(clock(0), "22:00");
        assert_eq!(clock(125), "00:05");
    }

    #[test]
    #[ignore = "campaign check, a minute or two"]
    fn every_night_needs_loops_and_the_answer_wins() {
        for (level, answer) in nights() {
            assert!(!answer.is_empty(), "{} has no answer", level.name);
            assert!(works(&level, &answer), "{}", level.name);
            assert!(!works(&level, &[]), "{} needs no loops", level.name);
            assert!(answer.len() <= level.budget);
        }
    }

    /// `cargo test -p gamecraft-sim --release nachtzug::tests::survey -- --ignored --nocapture`
    #[test]
    #[ignore = "search tool, prints seeds"]
    fn survey() {
        let mut all = Vec::new();
        for c in 0..5 {
            let mut found = Vec::new();
            for k in 0..4 {
                let want = [1usize, 2, 2, 3][k] + usize::from(c >= 3);
                let mut seed = (c as u64 + 1) * 1000 + k as u64 * 100;
                let mut got = 0;
                for _ in 0..1500 {
                    seed += 1;
                    let level = generate(c, k, seed, NAMES[c][k]);
                    if level.sites.len() > 24 {
                        continue;
                    }
                    if let Some((l, answer)) = finish(level, k) {
                        if answer.len() >= want && l.sites.len() >= answer.len() + 2 {
                            println!(
                                "{} {} seed {seed}: par {} of {} sites, {} trains",
                                CHAPTERS[c],
                                NAMES[c][k],
                                answer.len(),
                                l.sites.len(),
                                l.services.len()
                            );
                            got = seed;
                            break;
                        }
                    }
                }
                found.push(got);
            }
            println!("{}: {found:?}", CHAPTERS[c]);
            all.push(found);
        }
        println!("SEEDS {all:?}");
    }
}
