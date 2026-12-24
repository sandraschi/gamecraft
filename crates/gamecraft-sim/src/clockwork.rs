//! Uhrwerk: the clockwork inside a baroque tower, as a pure, deterministic model.
//!
//! A floor is a grid seen from above: stone landings, open shaft (void) and the
//! mechanisms that turn in it. Every mechanism has a phase that steps once per
//! tick around its period:
//!
//! - a **gate** owns some cells and opens each of them on some phases: a swing
//!   bridge across the shaft, a pendulum whose bob sweeps a landing, an arm of a
//!   turntable;
//! - a **wheel** carries a platform round a closed path of cells, one cell per
//!   tick; stand on the platform and it carries you.
//!
//! The clockmaker's apprentice moves one cell per tick, or waits. On later floors
//! the apprentice has a **clutch**: it can hold a mechanism still (and on some
//! floors run it backwards) while the rest keep turning. How many mechanisms can be
//! clutched at once is a property of the floor.
//!
//! Each tick: the apprentice acts (move, wait, or work a clutch), then every
//! mechanism steps (held ones stay, reversed ones step back), a rider moves with
//! its wheel, and the apprentice must then stand on something. A tick that would
//! drop the apprentice into the shaft or put a pendulum through it is not allowed:
//! the game rewinds it, the solver never takes it.
//!
//! [`solve`] is a breadth-first search over (position, every phase, every clutch),
//! so its answer is the fewest ticks (par). [`generate`] builds floors from a seed
//! and [`accept`] keeps only those that need what their wing teaches.

use std::collections::{HashMap, VecDeque};

/// Most mechanisms on one floor (the state packs into a `u64`).
pub const MAX_MECHS: usize = 6;

/// What a cell of the floor is, without mechanisms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    /// Open shaft: only a mechanism makes it walkable.
    Void,
    /// Stone landing.
    Stone,
    /// Where the apprentice starts (stone).
    Start,
    /// The stair to the next floor (stone): reach it to win.
    Exit,
}

/// How a mechanism looks; the rules do not care.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// A brass bridge that swings across the shaft.
    Bridge,
    /// A pendulum bob that sweeps a landing (the cell is closed while it passes).
    Pendulum,
    /// A turntable whose arms point one way, then the other.
    Turntable,
    /// A great wheel carrying a platform round its rim.
    Wheel,
}

/// The moving part of a mechanism.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Cells that are walkable only on some phases: `open[i]` is a bit mask over phases for `cells[i]`.
    Gate {
        /// Cells this gate owns.
        cells: Vec<(i32, i32)>,
        /// For each cell, bit `p` set means open at phase `p`.
        open: Vec<u16>,
    },
    /// A platform that rides round `path`, standing on `path[phase]`.
    Wheel {
        /// The closed path, one cell per phase.
        path: Vec<(i32, i32)>,
    },
}

/// One mechanism.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mech {
    /// What it does.
    pub part: Part,
    /// Phases in one turn (a wheel's is its path length).
    pub period: u8,
    /// Phase at the start of the floor.
    pub start: u8,
    /// How it is drawn.
    pub style: Style,
}

/// One floor of the tower.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Floor {
    /// Name shown on the floor.
    pub name: String,
    /// Cells across.
    pub w: i32,
    /// Cells down.
    pub h: i32,
    /// Row-major tiles.
    pub tiles: Vec<Tile>,
    /// The mechanisms.
    pub mechs: Vec<Mech>,
    /// How many mechanisms may be clutched at once (0: no clutch on this floor).
    pub clutches: u8,
    /// Whether a clutch may also run a mechanism backwards.
    pub reverse: bool,
}

/// What a clutch does to its mechanism.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Turning with the clock.
    Run,
    /// Held still.
    Hold,
    /// Turning against the clock.
    Back,
}

/// One tick's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    /// Stand still.
    Wait,
    /// Step one cell: (dx, dy).
    Step(i32, i32),
    /// Put mechanism `0` into mode `1`.
    Clutch(usize, Mode),
}

/// Where everything is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct State {
    /// Apprentice cell.
    pub x: i32,
    /// Apprentice cell.
    pub y: i32,
    /// Phase of each mechanism (only the first `mechs.len()` matter).
    pub phase: [u8; MAX_MECHS],
    /// Clutch of each mechanism.
    pub mode: [Mode; MAX_MECHS],
}

const STEPS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

impl Floor {
    /// Tile at a cell; outside the floor is void.
    #[must_use]
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return Tile::Void;
        }
        usize::try_from(y * self.w + x)
            .ok()
            .and_then(|i| self.tiles.get(i).copied())
            .unwrap_or(Tile::Void)
    }

    /// The start cell.
    #[must_use]
    pub fn start(&self) -> (i32, i32) {
        self.find(Tile::Start).unwrap_or((0, 0))
    }

    /// The exit cell.
    #[must_use]
    pub fn exit(&self) -> (i32, i32) {
        self.find(Tile::Exit).unwrap_or((0, 0))
    }

    fn find(&self, want: Tile) -> Option<(i32, i32)> {
        (0..self.h)
            .flat_map(|y| (0..self.w).map(move |x| (x, y)))
            .find(|&(x, y)| self.tile(x, y) == want)
    }

    /// The state the floor starts in.
    #[must_use]
    pub fn initial(&self) -> State {
        let (x, y) = self.start();
        let mut phase = [0u8; MAX_MECHS];
        for (p, m) in phase.iter_mut().zip(&self.mechs) {
            *p = m.start % m.period.max(1);
        }
        State {
            x,
            y,
            phase,
            mode: [Mode::Run; MAX_MECHS],
        }
    }

    /// Where a wheel's platform is in a state.
    #[must_use]
    pub fn platform(&self, m: usize, s: &State) -> Option<(i32, i32)> {
        match &self.mechs.get(m)?.part {
            Part::Wheel { path } => path.get(usize::from(s.phase[m])).copied(),
            Part::Gate { .. } => None,
        }
    }

    /// Is a gate cell open in a state? `None` if no gate owns the cell.
    fn gate_open(&self, x: i32, y: i32, s: &State) -> Option<bool> {
        let mut owned = false;
        for (m, mech) in self.mechs.iter().enumerate() {
            if let Part::Gate { cells, open } = &mech.part {
                for (c, mask) in cells.iter().zip(open) {
                    if *c == (x, y) {
                        owned = true;
                        if mask & (1u16 << s.phase[m]) == 0 {
                            return Some(false);
                        }
                    }
                }
            }
        }
        owned.then_some(true)
    }

    /// Can the apprentice stand on a cell in a state?
    #[must_use]
    pub fn walkable(&self, x: i32, y: i32, s: &State) -> bool {
        if (0..self.mechs.len()).any(|m| self.platform(m, s) == Some((x, y))) {
            return true;
        }
        match self.tile(x, y) {
            Tile::Void => self.gate_open(x, y, s) == Some(true),
            _ => self.gate_open(x, y, s) != Some(false),
        }
    }

    /// One tick. `None` if the action is not allowed or leaves the apprentice
    /// with nothing to stand on (the shaft, or a pendulum passing through).
    #[must_use]
    pub fn step(&self, s: &State, a: Action) -> Option<State> {
        let mut n = *s;
        match a {
            Action::Wait => {}
            Action::Step(dx, dy) => {
                if dx.abs() + dy.abs() != 1 || !self.walkable(s.x + dx, s.y + dy, s) {
                    return None;
                }
                n.x += dx;
                n.y += dy;
            }
            Action::Clutch(m, mode) => {
                if m >= self.mechs.len()
                    || s.mode[m] == mode
                    || (mode == Mode::Back && !self.reverse)
                {
                    return None;
                }
                n.mode[m] = mode;
                let engaged = n.mode[..self.mechs.len()]
                    .iter()
                    .filter(|&&md| md != Mode::Run)
                    .count();
                if engaged > usize::from(self.clutches) {
                    return None;
                }
            }
        }
        // who rides a wheel into the next tick
        let rider = (0..self.mechs.len()).find(|&m| self.platform(m, &n) == Some((n.x, n.y)));
        for (m, mech) in self.mechs.iter().enumerate() {
            let p = mech.period.max(1);
            n.phase[m] = match n.mode[m] {
                Mode::Run => (n.phase[m] + 1) % p,
                Mode::Hold => n.phase[m],
                Mode::Back => (n.phase[m] + p - 1) % p,
            };
        }
        if let Some(m) = rider {
            if let Some((x, y)) = self.platform(m, &n) {
                n.x = x;
                n.y = y;
            }
        }
        self.walkable(n.x, n.y, &n).then_some(n)
    }

    /// Every action that could be tried from a state (before checking it is allowed).
    #[must_use]
    pub fn actions(&self) -> Vec<Action> {
        let mut out = vec![Action::Wait];
        out.extend(STEPS.iter().map(|&(dx, dy)| Action::Step(dx, dy)));
        if self.clutches > 0 {
            for m in 0..self.mechs.len() {
                out.push(Action::Clutch(m, Mode::Run));
                out.push(Action::Clutch(m, Mode::Hold));
                if self.reverse {
                    out.push(Action::Clutch(m, Mode::Back));
                }
            }
        }
        out
    }

    /// Has the apprentice reached the stair?
    #[must_use]
    pub fn won(&self, s: &State) -> bool {
        (s.x, s.y) == self.exit()
    }
}

/// What the solver may use; the acceptance checks switch parts off.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    /// Allow waiting.
    pub wait: bool,
    /// Allow the clutch (as many as the floor has).
    pub clutch: bool,
    /// Give up after this many states.
    pub budget: usize,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            wait: true,
            clutch: true,
            budget: 3_000_000,
        }
    }
}

/// Fewest-tick answer: the actions, or `None` if there is none within the budget.
#[must_use]
pub fn solve(floor: &Floor, rules: Rules) -> Option<Vec<Action>> {
    solve_from(floor, floor.initial(), rules)
}

/// Fewest-tick answer from any state, for a hint or to tell whether a player is at a dead end.
#[must_use]
pub fn solve_from(floor: &Floor, start: State, rules: Rules) -> Option<Vec<Action>> {
    if floor.won(&start) {
        return Some(Vec::new());
    }
    let actions: Vec<Action> = floor
        .actions()
        .into_iter()
        .filter(|a| match a {
            Action::Wait => rules.wait,
            Action::Clutch(..) => rules.clutch,
            Action::Step(..) => true,
        })
        .collect();
    let mut came: HashMap<State, (State, Action)> = HashMap::new();
    let mut queue = VecDeque::from([start]);
    came.insert(start, (start, Action::Wait));
    while let Some(s) = queue.pop_front() {
        for &a in &actions {
            let Some(n) = floor.step(&s, a) else { continue };
            if came.contains_key(&n) {
                continue;
            }
            came.insert(n, (s, a));
            if floor.won(&n) {
                let mut path = vec![a];
                let mut cur = s;
                while cur != start {
                    let Some(&(prev, act)) = came.get(&cur) else {
                        break;
                    };
                    path.push(act);
                    cur = prev;
                }
                path.reverse();
                return Some(path);
            }
            if came.len() > rules.budget {
                return None;
            }
            queue.push_back(n);
        }
    }
    None
}

/// Replay actions from the start; the states visited (first is the start), or `None` if one is not allowed.
#[must_use]
pub fn replay(floor: &Floor, actions: &[Action]) -> Option<Vec<State>> {
    let mut s = floor.initial();
    let mut out = vec![s];
    for &a in actions {
        s = floor.step(&s, a)?;
        out.push(s);
    }
    Some(out)
}

// ---------------------------------------------------------------- generator

/// What a wing of the tower teaches: its mechanisms, its clutch, its size.
#[derive(Debug, Clone, Copy)]
pub struct WingSpec {
    /// Clutches the floor gives (0 = none).
    pub clutches: u8,
    /// Clutch can run backwards.
    pub reverse: bool,
    /// Styles the generator may use.
    pub styles: &'static [Style],
    /// Spans between start and exit (each a mechanism or a pair of them).
    pub spans: u8,
    /// Par must be at least this.
    pub min_par: usize,
    /// Par must be at most this.
    pub max_par: usize,
}

/// A tiny seeded generator (splitmix64), so a seed always makes the same floor.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// Seeded.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9e37_79b9_7f4a_7c15)
    }
    /// Next raw value.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// Uniform in `0..n` (n > 0).
    pub fn below(&mut self, n: u32) -> u32 {
        u32::try_from(self.next_u64() % u64::from(n.max(1))).unwrap_or(0)
    }
    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        let span = u32::try_from(hi - lo + 1).unwrap_or(1);
        lo + i32::try_from(self.below(span)).unwrap_or(0)
    }
}

/// `run` consecutive phases from `first`, wrapping round the period.
fn run_mask(period: u8, first: u8, run: u8) -> u16 {
    let mut m = 0u16;
    for k in 0..run.min(period) {
        m |= 1u16 << ((first + k) % period.max(1));
    }
    m
}

/// A random proper, non-empty subset of `0..period` as a mask, with `open` phases in it.
fn mask(rng: &mut Rng, period: u8, open: u8) -> u16 {
    let mut m = 0u16;
    let want = open.clamp(1, period.saturating_sub(1).max(1));
    let mut guard = 0;
    while m.count_ones() < u32::from(want) && guard < 64 {
        m |= 1u16 << rng.below(u32::from(period));
        guard += 1;
    }
    m
}

/// Build a floor from a seed. The floor is a row of landings across the shaft,
/// joined by mechanisms; it may well be unsolvable or too easy, which [`accept`] decides.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn generate(seed: u64, wing: &WingSpec, name: &str) -> Floor {
    let mut rng = Rng::new(seed);
    let spans = i32::from(wing.spans);
    // each span takes 3 to 4 columns; landings are 2 wide
    let w = 4 + spans * 4 + 2;
    let h = 9;
    let mut tiles = vec![Tile::Void; usize::try_from(w * h).unwrap_or(0)];
    let set = |tiles: &mut Vec<Tile>, x: i32, y: i32, t: Tile| {
        if let Ok(i) = usize::try_from(y * w + x) {
            if x >= 0 && y >= 0 && x < w && y < h {
                if let Some(c) = tiles.get_mut(i) {
                    *c = t;
                }
            }
        }
    };
    let mut mechs: Vec<Mech> = Vec::new();
    // first landing
    let mut row = 4;
    for y in 3..=5 {
        for x in 1..=2 {
            set(&mut tiles, x, y, Tile::Stone);
        }
    }
    set(&mut tiles, 1, row, Tile::Start);
    let mut x0 = 2; // last stone column of the current landing
    let mut used_signature = false;
    for span in 0..spans {
        let mut style =
            wing.styles[usize::try_from(rng.below(u32::try_from(wing.styles.len()).unwrap_or(1)))
                .unwrap_or(0)];
        // the wing's own mechanism (its first style) always appears at least once
        if span == spans - 1 && !used_signature {
            style = wing.styles[0];
        }
        used_signature |= style == wing.styles[0];
        let len = rng.range(2, 3); // cells of shaft to cross
        let next_row = (row + rng.range(-2, 2)).clamp(2, 6);
        let x1 = x0 + len + 1; // first stone column of the next landing
        match style {
            Style::Bridge => {
                // a bridge stays across for a run of phases: long enough to walk over,
                // or (on clutch floors) too short unless you hold it
                let period = u8::try_from(rng.range(3, 6)).unwrap_or(4);
                let longest = (len + 2).min(i32::from(period) - 1);
                let run = u8::try_from(rng.range(1, longest.max(1))).unwrap_or(1);
                let open = run_mask(
                    period,
                    u8::try_from(rng.below(u32::from(period))).unwrap_or(0),
                    run,
                );
                let cells: Vec<(i32, i32)> = (x0 + 1..x1).map(|x| (x, row)).collect();
                let n = cells.len();
                mechs.push(Mech {
                    part: Part::Gate {
                        cells,
                        open: vec![open; n],
                    },
                    period,
                    start: u8::try_from(rng.below(u32::from(period))).unwrap_or(0),
                    style,
                });
            }
            Style::Pendulum => {
                for x in x0 + 1..x1 {
                    set(&mut tiles, x, row, Tile::Stone);
                }
                let period = u8::try_from(rng.range(2, 4)).unwrap_or(3);
                let cx = rng.range(x0 + 1, x1 - 1);
                let blocked = mask(&mut rng, period, 1);
                let open = !blocked & ((1u16 << period) - 1);
                mechs.push(Mech {
                    part: Part::Gate {
                        cells: vec![(cx, row)],
                        open: vec![open],
                    },
                    period,
                    start: u8::try_from(rng.below(u32::from(period))).unwrap_or(0),
                    style,
                });
            }
            Style::Turntable => {
                // a cross in the shaft: the east-west arm joins the landings on some phases
                let cx = x0 + 1 + (x1 - x0 - 1) / 2;
                let period = if rng.below(2) == 0 { 2u8 } else { 4u8 };
                let ew: u16 = if period == 2 { 0b01 } else { 0b0101 };
                let ns: u16 = !ew & ((1u16 << period) - 1);
                let mut cells = vec![(cx, row)];
                let mut open = vec![(1u16 << period) - 1];
                for x in x0 + 1..x1 {
                    if x != cx {
                        cells.push((x, row));
                        open.push(ew);
                    }
                }
                for y in [row - 1, row + 1] {
                    cells.push((cx, y));
                    open.push(ns);
                }
                mechs.push(Mech {
                    part: Part::Gate { cells, open },
                    period,
                    start: u8::try_from(rng.below(u32::from(period))).unwrap_or(0),
                    style,
                });
            }
            Style::Wheel => {
                // a rectangular loop between the two landings; its platform passes both
                let top = row.min(next_row) - 1;
                let bottom = row.max(next_row) + 1;
                let (left, right) = (x0 + 1, x1 - 1);
                let mut path = Vec::new();
                for x in left..=right {
                    path.push((x, top));
                }
                for y in top + 1..=bottom {
                    path.push((right, y));
                }
                for x in (left..right).rev() {
                    path.push((x, bottom));
                }
                for y in (top + 1..bottom).rev() {
                    path.push((left, y));
                }
                let period = u8::try_from(path.len()).unwrap_or(8);
                mechs.push(Mech {
                    part: Part::Wheel { path },
                    period,
                    start: u8::try_from(rng.below(u32::from(period))).unwrap_or(0),
                    style,
                });
            }
        }
        // the next landing
        for y in next_row - 1..=next_row + 1 {
            for x in x1..=x1 + 1 {
                set(&mut tiles, x, y, Tile::Stone);
            }
        }
        // a wheel joins landings anywhere on its rim; others need the landing in line
        if style != Style::Wheel && next_row != row {
            for y in row.min(next_row)..=row.max(next_row) {
                set(&mut tiles, x1, y, Tile::Stone);
            }
        }
        row = next_row;
        x0 = x1 + 1;
    }
    set(&mut tiles, x0, row, Tile::Exit);
    Floor {
        name: name.to_string(),
        w,
        h,
        tiles,
        mechs,
        clutches: wing.clutches,
        reverse: wing.reverse,
    }
}

/// Why a floor was accepted: par and what it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// Fewest ticks.
    pub par: usize,
    /// The answer.
    pub answer: Vec<Action>,
}

/// Keep a floor only if: it can be done; par is in range; on a floor without a
/// clutch, waiting matters (no answer without waiting); on a clutch floor, the
/// clutch matters (no answer without it); on a reverse floor, running backwards
/// matters (holding alone takes at least three ticks more).
#[must_use]
pub fn accept(floor: &Floor, wing: &WingSpec) -> Option<Verdict> {
    let answer = solve(floor, Rules::default())?;
    let par = answer.len();
    if par < wing.min_par || par > wing.max_par {
        return None;
    }
    // timing must matter: without a clutch, no answer that never waits; with one,
    // no answer that never touches it (working a clutch takes a tick, so it can
    // stand in for waiting and the wait test would say nothing)
    if floor.clutches == 0
        && solve(
            floor,
            Rules {
                wait: false,
                ..Rules::default()
            },
        )
        .is_some()
    {
        return None;
    }
    if floor.clutches > 0
        && solve(
            floor,
            Rules {
                clutch: false,
                ..Rules::default()
            },
        )
        .is_some()
    {
        return None;
    }
    if floor.reverse {
        // holding and waiting can reach any phase in the end, so running backwards
        // is rarely needed to get through; it has to be the clever way: without it
        // the floor takes at least three ticks more (or cannot be done)
        let hold_only = Floor {
            reverse: false,
            ..floor.clone()
        };
        if solve(&hold_only, Rules::default()).is_some_and(|a| a.len() < par + 3) {
            return None;
        }
    }
    Some(Verdict { par, answer })
}

/// The tower's wings, bottom to top.
pub const WINGS: [(&str, WingSpec); 5] = [
    (
        "The Escapement",
        WingSpec {
            clutches: 0,
            reverse: false,
            styles: &[Style::Bridge, Style::Pendulum],
            spans: 2,
            min_par: 8,
            max_par: 40,
        },
    ),
    (
        "The Clutch",
        WingSpec {
            clutches: 1,
            reverse: false,
            styles: &[Style::Bridge, Style::Pendulum],
            spans: 3,
            min_par: 10,
            max_par: 50,
        },
    ),
    (
        "The Great Wheel",
        WingSpec {
            clutches: 1,
            reverse: false,
            styles: &[Style::Wheel, Style::Bridge, Style::Pendulum],
            spans: 3,
            min_par: 12,
            max_par: 60,
        },
    ),
    (
        "Against the Hour",
        WingSpec {
            clutches: 1,
            reverse: true,
            styles: &[Style::Turntable, Style::Bridge, Style::Wheel],
            spans: 3,
            min_par: 12,
            max_par: 60,
        },
    ),
    (
        "The Carillon",
        WingSpec {
            clutches: 2,
            reverse: true,
            styles: &[
                Style::Bridge,
                Style::Wheel,
                Style::Turntable,
                Style::Pendulum,
            ],
            spans: 3,
            min_par: 16,
            max_par: 80,
        },
    ),
];

/// Floor names, four per wing.
pub const NAMES: [[&str; 4]; 5] = [
    ["First Tick", "The Anchor", "Verge and Foliot", "Deadbeat"],
    ["Mainspring", "Fusee", "Stop Work", "Remontoire"],
    ["Hour Wheel", "Minute Train", "The Orrery", "Great Wheel"],
    ["Retrograde", "Equation of Time", "Moon Phase", "Backlash"],
    [
        "Quarter Bells",
        "Change Ringing",
        "The Jacquemart",
        "Twelve Strokes",
    ],
];

/// Seed of each floor, found with the ignored `survey` test; `floors()` rebuilds them.
pub const SEEDS: [[u64; 4]; 5] = [
    [18, 30, 114, 194],
    [100_001, 100_002, 100_003, 100_004],
    [200_001, 200_002, 200_004, 200_005],
    [300_023, 300_045, 300_071, 300_081],
    [400_007, 400_025, 400_064, 400_094],
];

/// The whole tower, bottom floor first.
#[must_use]
pub fn floors() -> Vec<Floor> {
    let mut out = Vec::new();
    for (wi, (_, wing)) in WINGS.iter().enumerate() {
        for (fi, seed) in SEEDS[wi].iter().enumerate() {
            out.push(generate(*seed, wing, NAMES[wi][fi]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> Floor {
        // S . [bridge] . E: the bridge opens on phase 1 of 2
        let w = 5;
        let mut tiles = vec![Tile::Stone; 5];
        tiles[0] = Tile::Start;
        tiles[2] = Tile::Void;
        tiles[4] = Tile::Exit;
        Floor {
            name: "tiny".into(),
            w,
            h: 1,
            tiles,
            mechs: vec![Mech {
                part: Part::Gate {
                    cells: vec![(2, 0)],
                    open: vec![0b10],
                },
                period: 2,
                start: 0,
                style: Style::Bridge,
            }],
            clutches: 1,
            reverse: false,
        }
    }

    #[test]
    fn bridge_must_be_open_to_step_on_and_to_stay_on() {
        let f = tiny();
        let s0 = f.initial();
        // tick 1: step to (1,0); the bridge turns to phase 1 (open)
        let s1 = f.step(&s0, Action::Step(1, 0));
        assert!(s1.is_some());
        let s1 = s1.unwrap_or(s0);
        // stepping on now works, but the bridge closes under you on the same tick
        assert!(f.step(&s1, Action::Step(1, 0)).is_none());
        // with the bridge held open it holds
        let held = f.step(&s1, Action::Clutch(0, Mode::Hold)).unwrap_or(s1);
        assert_eq!(held.phase[0], 1);
        let on = f.step(&held, Action::Step(1, 0));
        assert!(on.is_some());
    }

    #[test]
    fn solver_finds_the_fewest_ticks_and_replay_agrees() {
        let f = tiny();
        let answer = solve(&f, Rules::default()).unwrap_or_default();
        assert_ne!(answer.len(), 0);
        let states = replay(&f, &answer).unwrap_or_default();
        assert!(states.last().is_some_and(|s| f.won(s)));
        // without the clutch there is no way across (the bridge is never open two ticks running)
        assert!(solve(
            &f,
            Rules {
                clutch: false,
                ..Rules::default()
            }
        )
        .is_none());
    }

    #[test]
    fn a_wheel_carries_its_rider() {
        // three cells: start, wheel rim (path of two cells 1 and 2... ), exit
        let mut tiles = vec![Tile::Void; 4];
        tiles[0] = Tile::Start;
        tiles[3] = Tile::Exit;
        let f = Floor {
            name: "wheel".into(),
            w: 4,
            h: 1,
            tiles,
            mechs: vec![Mech {
                part: Part::Wheel {
                    path: vec![(1, 0), (2, 0)],
                },
                period: 2,
                start: 0,
                style: Style::Wheel,
            }],
            clutches: 0,
            reverse: false,
        };
        let s0 = f.initial();
        // the platform is at (1,0) now; step on, it carries you to (2,0)
        let s1 = f.step(&s0, Action::Step(1, 0));
        assert_eq!(s1.map(|s| (s.x, s.y)), Some((2, 0)));
        let answer = solve(&f, Rules::default()).unwrap_or_default();
        assert_eq!(answer.len(), 2);
    }

    #[test]
    fn clutch_limit_and_reverse_permission_hold() {
        let mut f = tiny();
        let s0 = f.initial();
        assert!(f.step(&s0, Action::Clutch(0, Mode::Back)).is_none());
        f.reverse = true;
        let back = f.step(&s0, Action::Clutch(0, Mode::Back));
        assert_eq!(back.map(|s| s.phase[0]), Some(1));
        f.clutches = 0;
        assert!(f.step(&s0, Action::Clutch(0, Mode::Hold)).is_none());
    }

    #[test]
    fn generator_is_deterministic() {
        let (_, wing) = WINGS[2];
        assert_eq!(generate(77, &wing, "a"), generate(77, &wing, "a"));
    }

    /// Finds seeds for `SEEDS`: `cargo test -p gamecraft-sim survey -- --ignored --nocapture`.
    #[test]
    #[ignore = "search tool, prints seeds"]
    fn survey() {
        for (wi, (wname, wing)) in WINGS.iter().enumerate() {
            let mut seeds = Vec::new();
            let first = 1u64 + u64::try_from(wi).unwrap_or(0) * 100_000;
            let (mut unsolved, mut short, mut nowait, mut noclutch) = (0, 0, 0, 0);
            let mut seed = first;
            while seeds.len() < 4 && seed < first + 20_000 {
                let f = generate(seed, wing, "survey");
                match solve(&f, Rules::default()) {
                    None => unsolved += 1,
                    Some(a) if a.len() < wing.min_par || a.len() > wing.max_par => short += 1,
                    Some(_) => {
                        if f.clutches == 0
                            && solve(
                                &f,
                                Rules {
                                    wait: false,
                                    ..Rules::default()
                                },
                            )
                            .is_some()
                        {
                            nowait += 1;
                        } else if let Some(v) = accept(&f, wing) {
                            println!("{wname} seed {seed}: par {}", v.par);
                            seeds.push(seed);
                        } else {
                            noclutch += 1;
                        }
                    }
                }
                seed += 1;
            }
            println!("{wname}: tried {}, unsolved {unsolved}, par out of range {short}, no wait needed {nowait}, power not needed {noclutch}", seed - first);
            println!(
                "[{}],",
                seeds
                    .iter()
                    .map(u64::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
}
