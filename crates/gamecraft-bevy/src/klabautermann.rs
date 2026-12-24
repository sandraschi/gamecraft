//! Klabautermann, the clumsy playtester (feature `render`, for the keyboard).
//!
//! The gates play every level perfectly, so they only prove that a perfect player can win.
//! Klabautermann plays badly on purpose: he hammers keys, leans on one, leaves the map open
//! and wanders off. He presses the real keys (through Bevy's keyboard state, with the key
//! repeats Windows sends), so the map and the controls are under test, not just the rules.
//! Afterwards a sober player takes the game over as it was left and tries to finish the
//! level. What went wrong on the way comes back as a [`Verdict`].
//!
//! A run depends only on game, level, persona, seed and length, so the seed is the replay:
//! the game itself plays the same run in its window with `--clumsy masher:7`.
//!
//! What it cannot see: anything only a picture shows, mouse, pads and sound. It does not
//! know what is fun, either.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use bevy::ecs::schedule::{ScheduleLabel, SingleThreadedExecutor};
use bevy::input::{InputPlugin, InputSystems};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use gamecraft_sim::clockwork::{solve_from, Action, Mode, Rng, Rules, State};
use gamecraft_sim::kodama::{autopilot, Order, ARENA};
use gamecraft_sim::nachtzug::Outcome;

use crate::campaign::Campaign;
use crate::kodama::{KodamaLogicPlugin, Spirit, Valley};
use crate::map::{MapPlugin, MapState};
use crate::nachtzug::{Dispatch, NachtzugLogicPlugin, Phase};
use crate::pad::PadSet;
use crate::render_kodama::{CamMode, KodamaKeysPlugin};
use crate::render_nachtzug::NachtzugKeysPlugin;
use crate::render_uhrwerk::UhrwerkKeysPlugin;
use crate::uhrwerk::{Climb, NextAction, Tower, UhrwerkLogicPlugin, TICK_SECONDS};

/// Frames per second of a run, in the window and without one.
pub const FPS: u32 = 60;
/// Frames before a held key starts to repeat, and between repeats (Windows defaults, about).
const REPEAT_AFTER: u32 = 30;
const REPEAT_EVERY: u32 = 2;
/// Frames the game may run on behind the open map before it counts.
const BEHIND_MAP: u32 = 120;

/// A game he can play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Game {
    /// Twenty clocktower floors.
    Uhrwerk,
    /// Sixteen valleys.
    Kodama,
    /// Twenty nights.
    Nachtzug,
}

impl Game {
    /// Every game.
    pub const ALL: [Self; 3] = [Self::Uhrwerk, Self::Kodama, Self::Nachtzug];

    /// Lowercase name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Uhrwerk => "uhrwerk",
            Self::Kodama => "kodama",
            Self::Nachtzug => "nachtzug",
        }
    }

    /// From its lowercase name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.name() == name)
    }

    /// Levels in the campaign.
    #[must_use]
    pub const fn levels(self) -> usize {
        match self {
            Self::Kodama => 16,
            Self::Uhrwerk | Self::Nachtzug => 20,
        }
    }

    /// The game's flag for the starting level.
    #[must_use]
    pub const fn level_flag(self) -> &'static str {
        match self {
            Self::Uhrwerk => "--floor",
            Self::Kodama => "--valley",
            Self::Nachtzug => "--night",
        }
    }

    /// Keys that do something besides steering.
    const fn acts(self) -> &'static [KeyCode] {
        match self {
            Self::Uhrwerk => &[
                KeyCode::Space,
                KeyCode::Enter,
                KeyCode::Backspace,
                KeyCode::Tab,
                KeyCode::KeyH,
                KeyCode::KeyR,
            ],
            Self::Kodama => &[
                KeyCode::Digit1,
                KeyCode::Digit2,
                KeyCode::Digit3,
                KeyCode::KeyX,
                KeyCode::KeyC,
            ],
            Self::Nachtzug => &[
                KeyCode::Space,
                KeyCode::Enter,
                KeyCode::Equal,
                KeyCode::Minus,
            ],
        }
    }
}

const STEER: [KeyCode; 8] = [
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::KeyW,
    KeyCode::KeyS,
    KeyCode::KeyA,
    KeyCode::KeyD,
];
/// Keys every game shares, and two that do nothing anywhere.
const COMMON: [KeyCode; 6] = [
    KeyCode::KeyM,
    KeyCode::Escape,
    KeyCode::F1,
    KeyCode::ShiftLeft,
    KeyCode::KeyQ,
    KeyCode::KeyJ,
];

/// A way of playing badly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Persona {
    /// Hits any key, fast, often two at once.
    Masher,
    /// Leans on one direction and walks into every corner.
    Leaner,
    /// Hammers the action keys, sometimes without letting go.
    Impatient,
    /// Presses something, opens the map, forgets about it for seconds.
    Dreamer,
}

impl Persona {
    /// Every persona.
    pub const ALL: [Self; 4] = [Self::Masher, Self::Leaner, Self::Impatient, Self::Dreamer];

    /// Lowercase name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Masher => "masher",
            Self::Leaner => "leaner",
            Self::Impatient => "impatient",
            Self::Dreamer => "dreamer",
        }
    }

    /// From its lowercase name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// One thing fingers do to a key in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    /// Pressed.
    Down(KeyCode),
    /// Still held; the operating system sends the press again.
    Repeat(KeyCode),
    /// Let go.
    Up(KeyCode),
}

/// A persona's hands: the same seed always makes the same mistakes.
#[derive(Debug, Clone)]
pub struct Hands {
    rng: Rng,
    persona: Persona,
    acts: &'static [KeyCode],
    held: Vec<(KeyCode, u32)>,
    gap: u32,
    /// The key pressed last and for how long; only that one repeats.
    last: Option<(KeyCode, u32)>,
}

impl Hands {
    /// The hands of a run. The level is part of the seed: the same fumbling on twenty
    /// levels would try far fewer mistakes than it seems to.
    #[must_use]
    pub fn new(s: &Session) -> Self {
        let level = u64::try_from(s.level).unwrap_or(0);
        Self {
            rng: Rng::new(s.seed.wrapping_mul(1_000).wrapping_add(level)),
            persona: s.persona,
            acts: s.game.acts(),
            held: Vec::new(),
            gap: 20,
            last: None,
        }
    }

    fn between(&mut self, lo: i32, hi: i32) -> u32 {
        u32::try_from(self.rng.range(lo, hi)).unwrap_or(1)
    }

    fn pick(&mut self, from: &[KeyCode]) -> KeyCode {
        let n = u32::try_from(from.len()).unwrap_or(1);
        let i = usize::try_from(self.rng.below(n)).unwrap_or(0);
        from.get(i).copied().unwrap_or(KeyCode::Space)
    }

    /// The next key, frames to hold it, frames until the one after.
    fn stroke(&mut self) -> (KeyCode, u32, u32) {
        let acts = self.acts;
        let roll = self.rng.below(100);
        match self.persona {
            Persona::Masher => {
                let key = match roll {
                    0..40 => self.pick(&STEER),
                    40..85 => self.pick(acts),
                    _ => self.pick(&COMMON),
                };
                (key, self.between(2, 8), self.between(1, 12))
            }
            Persona::Leaner => {
                let key = match roll {
                    0..80 => self.pick(&STEER),
                    80..95 => self.pick(acts),
                    _ => self.pick(&COMMON),
                };
                let hold = self.between(40, 240);
                let rest = self.between(1, 40);
                (key, hold, hold + rest)
            }
            Persona::Impatient => {
                let key = match roll {
                    0..75 => self.pick(acts),
                    75..90 => self.pick(&COMMON),
                    _ => self.pick(&STEER),
                };
                let long = self.rng.below(100) < 15;
                if long {
                    // nothing else is pressed meanwhile, so the key repeats
                    let hold = self.between(40, 120);
                    (key, hold, hold + 5)
                } else {
                    (key, self.between(2, 6), self.between(2, 9))
                }
            }
            Persona::Dreamer => {
                let key = match roll {
                    0..30 => KeyCode::KeyM,
                    30..60 => self.pick(&STEER),
                    60..90 => self.pick(acts),
                    _ => self.pick(&COMMON),
                };
                (key, self.between(3, 12), self.between(20, 400))
            }
        }
    }

    /// What the hands do in the next frame.
    pub fn frame(&mut self) -> Vec<Touch> {
        let mut out = Vec::new();
        for (key, left) in &mut self.held {
            *left = left.saturating_sub(1);
            if *left == 0 {
                out.push(Touch::Up(*key));
            }
        }
        self.held.retain(|&(_, left)| left > 0);
        if let Some((key, age)) = self.last.as_mut() {
            if self.held.iter().any(|(k, _)| k == key) {
                *age += 1;
                if *age >= REPEAT_AFTER && (*age - REPEAT_AFTER).is_multiple_of(REPEAT_EVERY) {
                    out.push(Touch::Repeat(*key));
                }
            } else {
                self.last = None;
            }
        }
        if self.gap > 0 {
            self.gap -= 1;
            return out;
        }
        let (key, hold, gap) = self.stroke();
        self.gap = gap;
        if !self.held.iter().any(|&(k, _)| k == key) {
            self.held.push((key, hold));
            self.last = Some((key, 0));
            out.push(Touch::Down(key));
        }
        out
    }

    /// Let go of everything.
    pub fn let_go(&mut self) -> Vec<Touch> {
        self.last = None;
        self.held.drain(..).map(|(k, _)| Touch::Up(k)).collect()
    }
}

/// One run: which game, where, how badly, how long.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Session {
    /// The game.
    pub game: Game,
    /// Level to start on, from 0.
    pub level: usize,
    /// How he plays.
    pub persona: Persona,
    /// Which mistakes.
    pub seed: u64,
    /// Seconds of clumsiness before the sober player takes over.
    pub seconds: u32,
}

impl Session {
    /// The command that shows this run in the game's window.
    #[must_use]
    pub fn watch_command(&self) -> String {
        format!(
            "gamecraft-bevy-{} {} {} --clumsy {}:{} --clumsy-seconds {}",
            self.game.name(),
            self.game.level_flag(),
            self.level + 1,
            self.persona.name(),
            self.seed,
            self.seconds
        )
    }
}

/// How a key fared: presses the help line promises something for, and how many of them
/// changed nothing at all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Presses {
    /// Presses while the help line offered the key.
    pub all: u32,
    /// Presses that changed nothing.
    pub quiet: u32,
}

/// What a run found out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verdict {
    /// Things that are wrong, each once, with the frame it was first seen in.
    pub trouble: Vec<(String, u32)>,
    /// The sober player finished the level from the mess.
    pub rescued: bool,
    /// Uhrwerk: ticks that had to be wound back because the floor could no longer be won
    /// from where he stood (`None`: it still could, or another game).
    pub dead_end: Option<usize>,
    /// Keys that were pressed, by name.
    pub presses: BTreeMap<String, Presses>,
    /// Frames of the whole run.
    pub frames: u32,
    /// Fingerprint of everything that happened; the same run always gives the same one.
    pub digest: u64,
}

impl Verdict {
    fn note(&mut self, what: impl Into<String>, frame: u32) {
        let what = what.into();
        if !self.trouble.iter().any(|(t, _)| *t == what) {
            self.trouble.push((what, frame));
        }
    }
}

/// The sober player's plan.
#[derive(Debug, Clone, Default)]
struct Rescue {
    /// Frames left before giving up.
    left: u32,
    /// Results the game had when he took over.
    results: usize,
    /// Uhrwerk: wind back until this many earlier states are left.
    wind_to: Option<usize>,
    /// Uhrwerk: the way out, the next step of it, and the state expected before that step.
    way: Vec<Action>,
    at: usize,
    expected: Option<State>,
    /// The key being tapped and for how many frames.
    tap: Option<(KeyCode, u32)>,
}

#[derive(Debug, Clone)]
enum Stage {
    Clumsy,
    Sober(Box<Rescue>),
    /// Level finished; let the game save.
    Saving(u32),
    Done,
}

/// The playtester at work.
#[derive(Resource, Debug, Clone)]
pub struct Klabautermann {
    /// What he was asked to do.
    pub session: Session,
    /// What came of it so far.
    pub verdict: Verdict,
    hands: Hands,
    stage: Stage,
    paced: bool,
    before: Option<(KeyCode, String)>,
    map_was_open: bool,
    map_repeat: bool,
    clock_was: u64,
    behind_map: u32,
}

impl Klabautermann {
    /// Has the run ended?
    #[must_use]
    pub const fn done(&self) -> bool {
        matches!(self.stage, Stage::Done)
    }
}

/// Lets Klabautermann play. Add it after the game's logic plugin.
#[derive(Debug, Clone)]
pub struct KlabautermannPlugin {
    /// The run.
    pub session: Session,
    /// Hold the run to real time (for watching it).
    pub paced: bool,
    /// Where the game may save progress in this run (never the player's own).
    pub progress: Option<PathBuf>,
}

impl KlabautermannPlugin {
    /// Read `--clumsy PERSONA:SEED` and `--clumsy-seconds N` from a game's arguments.
    ///
    /// # Errors
    /// A message for the user when the persona, the seed or the length is not one.
    pub fn from_args(args: &[String], game: Game, level: usize) -> Result<Option<Self>, String> {
        let value = |name: &str| {
            args.iter()
                .position(|a| a == name)
                .map(|i| args.get(i + 1).map_or("", String::as_str))
        };
        let Some(spec) = value("--clumsy") else {
            return Ok(None);
        };
        let (persona, seed) = spec.split_once(':').unwrap_or((spec, "1"));
        let names: Vec<&str> = Persona::ALL.iter().map(|p| p.name()).collect();
        let persona = Persona::parse(persona)
            .ok_or_else(|| format!("--clumsy wants one of {}, as in masher:7", names.join(", ")))?;
        let seed = seed
            .parse()
            .map_err(|_| format!("--clumsy: {seed:?} is not a seed"))?;
        let seconds = match value("--clumsy-seconds") {
            Some(s) => s
                .parse()
                .map_err(|_| format!("--clumsy-seconds: {s:?} is not a number of seconds"))?,
            None => 60,
        };
        Ok(Some(Self {
            session: Session {
                game,
                level: level.min(game.levels() - 1),
                persona,
                seed,
                seconds,
            },
            paced: true,
            progress: None,
        }))
    }
}

impl Plugin for KlabautermannPlugin {
    fn build(&self, app: &mut App) {
        // never touch, or depend on, what the player has saved
        if let Some(mut c) = app.world_mut().get_resource_mut::<Campaign>() {
            c.best.clear();
            c.file = self
                .progress
                .as_ref()
                .map(|dir| dir.join(format!("{}.json", c.game)));
        }
        let s = self.session;
        app.insert_resource(match s.game {
            // exactly one step of the valley per frame
            Game::Kodama => TimeUpdateStrategy::FixedTimesteps(1),
            _ => TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / FPS),
        })
        .insert_resource(Klabautermann {
            session: s,
            verdict: Verdict::default(),
            hands: Hands::new(&s),
            stage: Stage::Clumsy,
            paced: self.paced,
            before: None,
            map_was_open: false,
            map_repeat: false,
            clock_was: 0,
            behind_map: 0,
        })
        .add_systems(PreUpdate, act.in_set(PadSet).after(InputSystems))
        .add_systems(Last, watch);
    }
}

fn act(world: &mut World) {
    world.resource_scope(|world, mut k: Mut<Klabautermann>| k.act(world));
}

fn watch(world: &mut World) {
    let paced = world.resource_scope(|world, mut k: Mut<Klabautermann>| {
        k.watch(world);
        k.paced && !k.done()
    });
    if paced {
        pace(world);
    }
}

/// Wait out the rest of a 60th of a second, whatever the monitor's refresh rate is.
fn pace(world: &mut World) {
    #[derive(Resource)]
    struct NextFrame(std::time::Instant);
    let now = std::time::Instant::now();
    let due = world.get_resource::<NextFrame>().map_or(now, |n| n.0);
    if due > now {
        std::thread::sleep(due - now);
    }
    world.insert_resource(NextFrame(due.max(now) + Duration::from_secs(1) / FPS));
}

impl Klabautermann {
    fn act(&mut self, world: &mut World) {
        self.before = None;
        self.map_repeat = false;
        if self.done() {
            return;
        }
        self.verdict.frames += 1;
        let frame = self.verdict.frames;
        let touches = match &mut self.stage {
            Stage::Clumsy if frame <= self.session.seconds.saturating_mul(FPS) => {
                let touches = self.hands.frame();
                self.expect_answer(world, &touches);
                touches
            }
            Stage::Clumsy => {
                self.hand_over(world);
                self.hands.let_go()
            }
            Stage::Sober(r) => sober(self.session.game, world, r, &mut self.verdict),
            Stage::Saving(_) | Stage::Done => Vec::new(),
        };
        let Some(mut keys) = world.get_resource_mut::<ButtonInput<KeyCode>>() else {
            return;
        };
        for touch in touches {
            match touch {
                Touch::Down(k) | Touch::Repeat(k) => keys.press(k),
                Touch::Up(k) => keys.release(k),
            }
            self.map_repeat |= touch == Touch::Repeat(KeyCode::KeyM);
        }
    }

    /// If exactly one key goes down and the help line promises that it does something,
    /// remember how things stood before.
    fn expect_answer(&mut self, world: &World, touches: &[Touch]) {
        let mut down = touches.iter().filter_map(|t| match t {
            Touch::Down(k) | Touch::Repeat(k) => Some(*k),
            Touch::Up(_) => None,
        });
        let (Some(key), None) = (down.next(), down.next()) else {
            return;
        };
        let fresh = touches.contains(&Touch::Down(key));
        if fresh && !map_open(world) && offered(self.session.game, world, key) {
            self.before = Some((key, answer(self.session.game, world)));
        }
    }

    fn hand_over(&mut self, world: &World) {
        let game = self.session.game;
        let mut r = Rescue {
            results: results(game, world),
            left: match game {
                Game::Uhrwerk => 200 * FPS,
                Game::Nachtzug => 600 * FPS,
                // the attempt under way and two fresh ones
                Game::Kodama => world
                    .get_resource::<Valley>()
                    .map_or(0, |v| 3 * (v.garden.level.time_limit + 5 * FPS)),
            },
            ..Rescue::default()
        };
        if game == Game::Uhrwerk {
            let (wind_to, back) = way_back(world);
            r.wind_to = wind_to;
            self.verdict.dead_end = back;
        }
        self.stage = Stage::Sober(Box::new(r));
    }

    fn watch(&mut self, world: &World) {
        if self.done() {
            return;
        }
        let game = self.session.game;
        let frame = self.verdict.frames;
        if let Some(what) = broken(game, world) {
            self.verdict.note(what, frame);
        }
        if let Some((key, before)) = self.before.take() {
            let p = self.verdict.presses.entry(format!("{key:?}")).or_default();
            p.all += 1;
            if before == answer(game, world) && !map_open(world) {
                p.quiet += 1;
            }
        }
        let (open, clock) = (map_open(world), clock(game, world));
        if self.map_repeat && open != self.map_was_open {
            self.verdict
                .note("holding M makes the level map flicker open and shut", frame);
        }
        if open && self.map_was_open && clock > self.clock_was {
            self.behind_map += 1;
            if self.behind_map == BEHIND_MAP {
                self.verdict.note(
                    "the game runs on behind the open level map, where the player cannot see it",
                    frame,
                );
            }
        }
        self.map_was_open = open;
        self.clock_was = clock;
        self.verdict.digest = fold(
            self.verdict.digest,
            &format!(
                "{open} {clock} {} {}",
                results(game, world),
                answer(game, world)
            ),
        );
        let next = match &mut self.stage {
            Stage::Sober(r) => {
                r.left = r.left.saturating_sub(1);
                if results(game, world) > r.results {
                    self.verdict.rescued = true;
                    Some(Stage::Saving(5))
                } else if r.left == 0 {
                    self.verdict
                        .note("a sober player could not finish the level from here", frame);
                    Some(Stage::Done)
                } else {
                    None
                }
            }
            Stage::Saving(0) => {
                if let Some(what) = lost_progress(world) {
                    self.verdict.note(what, frame);
                }
                Some(Stage::Done)
            }
            Stage::Saving(n) => {
                *n -= 1;
                None
            }
            Stage::Clumsy | Stage::Done => None,
        };
        if let Some(stage) = next {
            self.stage = stage;
        }
        if self.done() && self.paced {
            println!("{}", describe(&self.session, &self.verdict));
        }
    }
}

/// One line about a run.
#[must_use]
pub fn describe(s: &Session, v: &Verdict) -> String {
    let mut line = format!(
        "Klabautermann: {} level {}, {}:{}: {} after {} s [{:016x}]",
        s.game.name(),
        s.level + 1,
        s.persona.name(),
        s.seed,
        if v.rescued {
            "still winnable"
        } else {
            "NOT winnable"
        },
        v.frames / FPS,
        v.digest
    );
    for (what, frame) in &v.trouble {
        let _ = write!(line, "\n  {what} (first at {} s)", frame / FPS);
    }
    line
}

fn fold(seed: u64, text: &str) -> u64 {
    text.bytes().fold(seed ^ 0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn map_open(world: &World) -> bool {
    world.get_resource::<MapState>().is_some_and(|m| m.open)
}

/// Levels won so far.
fn results(game: Game, world: &World) -> usize {
    match game {
        Game::Uhrwerk => world.get_resource::<Climb>().map_or(0, |c| c.results.len()),
        Game::Kodama => world
            .get_resource::<Valley>()
            .map_or(0, |v| v.results.len()),
        Game::Nachtzug => world
            .get_resource::<Dispatch>()
            .map_or(0, |d| d.results.len()),
    }
}

/// The game's own clock while a level is being played (0 between levels).
fn clock(game: Game, world: &World) -> u64 {
    let ticks = match game {
        Game::Uhrwerk => world
            .get_resource::<Climb>()
            .filter(|c| c.done_for.is_none())
            // the hand of the clock moves between ticks too
            .map_or(0.0, |c| f64::from(c.ticks) + f64::from(c.tick_t)),
        Game::Kodama => world
            .get_resource::<Valley>()
            .filter(|v| v.ended_for.is_none())
            .map_or(0.0, |v| f64::from(v.garden.stats().tick)),
        Game::Nachtzug => world
            .get_resource::<Dispatch>()
            .filter(|d| d.phase == Phase::Running)
            .map_or(0.0, |d| f64::from(d.night.minute) + f64::from(d.frac)),
    };
    // positive floats order like their bits
    ticks.to_bits()
}

/// Everything a key press may change, as text.
fn answer(game: Game, world: &World) -> String {
    match game {
        Game::Uhrwerk => {
            let next = world.get_resource::<NextAction>().and_then(|n| n.0);
            world.get_resource::<Climb>().map_or_else(String::new, |c| {
                format!(
                    "{next:?} {:?} {} {} {}",
                    c.state, c.selected, c.paused, c.ticks
                )
            })
        }
        Game::Kodama => {
            let overview = world.get_resource::<CamMode>().is_some_and(|m| m.overview);
            let spirit = world.get_resource::<Spirit>();
            format!("{overview} {spirit:?}")
        }
        Game::Nachtzug => world
            .get_resource::<Dispatch>()
            .map_or_else(String::new, |d| {
                format!(
                    "{} {} {:?} {} {}",
                    d.index,
                    d.cursor,
                    d.built,
                    d.pace,
                    matches!(d.phase, Phase::Planning)
                )
            }),
    }
}

/// Does the help line on screen promise something for this key right now?
fn offered(game: Game, world: &World, key: KeyCode) -> bool {
    let steer = STEER.contains(&key);
    match game {
        Game::Uhrwerk => {
            let Some((c, t)) = world
                .get_resource::<Climb>()
                .zip(world.get_resource::<Tower>())
            else {
                return false;
            };
            let Some(floor) = t.floors.get(c.floor).filter(|_| c.done_for.is_none()) else {
                return false;
            };
            match key {
                KeyCode::Tab | KeyCode::KeyH => floor.clutches > 0,
                KeyCode::KeyR => floor.reverse,
                _ => steer || game.acts().contains(&key),
            }
        }
        // steering shows at once; what counts is whether the charms answer
        Game::Kodama => {
            game.acts().contains(&key)
                && world
                    .get_resource::<Valley>()
                    .is_some_and(|v| v.ended_for.is_none())
        }
        Game::Nachtzug => world.get_resource::<Dispatch>().is_some_and(|d| match key {
            KeyCode::Equal | KeyCode::Minus => d.phase == Phase::Running,
            KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::KeyW | KeyCode::KeyS => false,
            _ => d.phase == Phase::Planning && (steer || game.acts().contains(&key)),
        }),
    }
}

/// Something that must never be true, whatever anyone presses.
fn broken(game: Game, world: &World) -> Option<String> {
    match game {
        Game::Uhrwerk => {
            let c = world.get_resource::<Climb>()?;
            let floor = world.get_resource::<Tower>()?.floors.get(c.floor)?;
            if !floor.walkable(c.state.x, c.state.y, &c.state) {
                return Some("the apprentice stands on nothing".to_string());
            }
            (c.selected != 0 && c.selected >= floor.mechs.len())
                .then(|| "a gear is selected that the floor does not have".to_string())
        }
        Game::Kodama => {
            let v = world.get_resource::<Valley>()?;
            let s = world.get_resource::<Spirit>()?;
            if v.garden.charms.len() > v.garden.level.max_charms {
                return Some("more charms stand than the valley allows".to_string());
            }
            let inside = |p: f32| (0.0..=ARENA).contains(&p);
            if !inside(s.x) || !inside(s.y) {
                return Some("the spirit left the valley".to_string());
            }
            (!v.garden
                .px
                .iter()
                .chain(&v.garden.py)
                .all(|p| p.is_finite()))
            .then(|| "a creature has no position".to_string())
        }
        Game::Nachtzug => {
            let d = world.get_resource::<Dispatch>()?;
            if d.built.len() > d.level().budget {
                return Some("more loops are built than the budget allows".to_string());
            }
            (d.cursor >= d.order.len()).then(|| "the cursor points at no line point".to_string())
        }
    }
}

/// Is a level that was just won missing from the saved file?
fn lost_progress(world: &World) -> Option<String> {
    let c = world.get_resource::<Campaign>()?;
    let dir = c.file.as_ref()?.parent()?.to_path_buf();
    let again = Campaign::new(c.game, c.title, c.unit, c.levels.clone()).saved_in(Some(dir));
    (c.best.is_empty() || again.best != c.best)
        .then(|| "a level was won but quitting now would lose it".to_string())
}

/// How far the clock must be wound back before the floor can be won again: the history
/// length to wind to, and the ticks that costs (`None` when it can be won from here).
fn way_back(world: &World) -> (Option<usize>, Option<usize>) {
    let Some((c, t)) = world
        .get_resource::<Climb>()
        .zip(world.get_resource::<Tower>())
    else {
        return (None, None);
    };
    let Some(floor) = t.floors.get(c.floor).filter(|_| c.done_for.is_none()) else {
        return (None, None);
    };
    let winnable = |s: State| solve_from(floor, s, Rules::default()).is_some();
    if winnable(c.state) {
        return (None, None);
    }
    // once lost, always lost: every state before the mistake can be won, none after it
    let good = c.history.partition_point(|s| winnable(*s));
    let wind_to = good.saturating_sub(1);
    (Some(wind_to), Some(c.history.len() - wind_to))
}

/// The sober player's next touch.
fn sober(game: Game, world: &mut World, r: &mut Rescue, verdict: &mut Verdict) -> Vec<Touch> {
    // a tap is two frames down and two up
    if let Some((key, age)) = r.tap.as_mut() {
        *age += 1;
        let up = *age == 2;
        let (key, over) = (*key, *age >= 4);
        if over {
            r.tap = None;
        }
        return if up { vec![Touch::Up(key)] } else { Vec::new() };
    }
    let key = if map_open(world) {
        Some(KeyCode::Escape)
    } else {
        match game {
            Game::Uhrwerk => climb_on(world, r, verdict),
            Game::Kodama => {
                call_home(world);
                None
            }
            Game::Nachtzug => replan(world),
        }
    };
    key.map_or_else(Vec::new, |k| {
        r.tap = Some((k, 0));
        vec![Touch::Down(k)]
    })
}

fn climb_on(world: &World, r: &mut Rescue, verdict: &mut Verdict) -> Option<KeyCode> {
    let c = world.get_resource::<Climb>()?;
    let floor = world.get_resource::<Tower>()?.floors.get(c.floor)?;
    if c.done_for.is_some() {
        return None;
    }
    if !c.paused {
        return Some(KeyCode::Space);
    }
    if let Some(to) = r.wind_to {
        if c.history.len() > to {
            return Some(KeyCode::Backspace);
        }
        r.wind_to = None;
    }
    if r.expected != Some(c.state) {
        let Some(way) = solve_from(floor, c.state, Rules::default()) else {
            verdict.note(
                "winding back does not lead out of a dead end",
                verdict.frames,
            );
            return None;
        };
        r.way = way;
        r.at = 0;
        r.expected = Some(c.state);
    }
    let action = r.way.get(r.at).copied()?;
    let key = match action {
        Action::Wait => KeyCode::Enter,
        Action::Step(0, -1) => KeyCode::ArrowUp,
        Action::Step(0, _) => KeyCode::ArrowDown,
        Action::Step(-1, _) => KeyCode::ArrowLeft,
        Action::Step(..) => KeyCode::ArrowRight,
        Action::Clutch(m, _) if c.selected != m => return Some(KeyCode::Tab),
        Action::Clutch(_, Mode::Back) => KeyCode::KeyR,
        Action::Clutch(m, Mode::Run) if c.state.mode.get(m) == Some(&Mode::Back) => KeyCode::KeyR,
        Action::Clutch(_, Mode::Hold | Mode::Run) => KeyCode::KeyH,
    };
    r.at += 1;
    r.expected = floor.step(&c.state, action);
    Some(key)
}

/// The scripted spirit gives the orders itself; walking there by key is not modelled.
fn call_home(world: &mut World) {
    let order = world
        .get_resource::<Valley>()
        .filter(|v| v.ended_for.is_none())
        .map_or(Order::None, |v| autopilot(&v.garden));
    if let Some(mut s) = world.get_resource_mut::<Spirit>() {
        s.order = order;
    }
}

fn replan(world: &World) -> Option<KeyCode> {
    let d = world.get_resource::<Dispatch>()?;
    // hurry a night that is on, and the next one
    if d.pace > 0.02 && d.phase == Phase::Running && d.night.outcome == Outcome::Running {
        return Some(KeyCode::Equal);
    }
    if d.phase != Phase::Planning {
        return None;
    }
    let want = &d.nights.get(d.index)?.1;
    let wrong = |site: &usize| d.built.contains(site) && !want.contains(site);
    let missing = |site: &usize| !d.built.contains(site) && want.contains(site);
    let target = d
        .order
        .iter()
        .position(wrong)
        .or_else(|| d.order.iter().position(missing));
    Some(match target {
        None => KeyCode::Enter,
        Some(i) if i == d.cursor => KeyCode::Space,
        Some(_) => KeyCode::ArrowRight,
    })
}

/// Play one run without a window and report.
#[must_use]
pub fn run(session: Session, progress: Option<PathBuf>) -> Verdict {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).add_plugins(InputPlugin);
    match session.game {
        Game::Uhrwerk => app
            .add_plugins(UhrwerkLogicPlugin {
                autoplay: false,
                start_floor: session.level,
                tick_seconds: TICK_SECONDS,
            })
            .add_plugins(UhrwerkKeysPlugin),
        Game::Kodama => app
            .add_plugins(KodamaLogicPlugin {
                start: session.level,
                ..KodamaLogicPlugin::default()
            })
            .add_plugins(KodamaKeysPlugin),
        Game::Nachtzug => app
            .add_plugins(NachtzugLogicPlugin {
                start: session.level,
                ..NachtzugLogicPlugin::default()
            })
            .add_plugins(NachtzugKeysPlugin),
    };
    app.add_plugins(MapPlugin).add_plugins(KlabautermannPlugin {
        session,
        paced: false,
        progress,
    });
    for label in [PreUpdate.intern(), Update.intern(), FixedUpdate.intern()] {
        app.edit_schedule(label, |s| {
            s.set_executor(SingleThreadedExecutor::new());
        });
    }
    app.finish();
    app.cleanup();
    loop {
        app.update();
        let k = app.world().resource::<Klabautermann>();
        if k.done() {
            return k.verdict.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(game: Game, level: usize, persona: Persona) -> Session {
        Session {
            game,
            level,
            persona,
            seed: 1,
            seconds: 30,
        }
    }

    #[test]
    fn the_same_seed_makes_the_same_mistakes() {
        let play = |seed, level| {
            let mut s = session(Game::Uhrwerk, level, Persona::Masher);
            s.seed = seed;
            let mut h = Hands::new(&s);
            (0..2_000).map(|_| h.frame()).collect::<Vec<_>>()
        };
        assert_eq!(play(3, 0), play(3, 0));
        assert_ne!(play(3, 0), play(4, 0));
        assert_ne!(play(3, 0), play(3, 1), "each level sees its own mistakes");
        let s = session(Game::Nachtzug, 0, Persona::Impatient);
        assert_eq!(run(s, None), run(s, None));
    }

    #[test]
    fn every_key_that_goes_down_comes_up() {
        for persona in Persona::ALL {
            let mut h = Hands::new(&session(Game::Kodama, 0, persona));
            let mut down: Vec<KeyCode> = Vec::new();
            let mut touches: Vec<Touch> = (0..20_000).flat_map(|_| h.frame()).collect();
            touches.extend(h.let_go());
            for t in touches {
                match t {
                    Touch::Down(k) => {
                        assert!(!down.contains(&k), "{k:?} pressed twice");
                        down.push(k);
                    }
                    Touch::Repeat(k) => assert!(down.contains(&k), "{k:?} repeats in the air"),
                    Touch::Up(k) => down.retain(|d| *d != k),
                }
            }
            assert!(down.is_empty(), "{persona:?} still holds {down:?}");
        }
    }

    #[test]
    fn every_game_survives_every_persona_on_the_first_level() {
        for game in Game::ALL {
            for persona in Persona::ALL {
                let s = session(game, 0, persona);
                let v = run(s, None);
                assert!(v.trouble.is_empty() && v.rescued, "{}", describe(&s, &v));
            }
        }
    }

    /// Each way of playing badly must really hold M long enough to repeat now and then, or
    /// a clean report on the map says nothing.
    #[test]
    fn m_is_leaned_on_somewhere() {
        for persona in [Persona::Leaner, Persona::Impatient] {
            let leaned = (0..20).any(|level| {
                let mut h = Hands::new(&session(Game::Uhrwerk, level, persona));
                (0..3_600).any(|_| h.frame().contains(&Touch::Repeat(KeyCode::KeyM)))
            });
            assert!(leaned, "{persona:?}");
        }
    }

    #[test]
    fn arguments_are_read_or_refused() {
        let args = |s: &str| s.split(' ').map(str::to_string).collect::<Vec<_>>();
        let read = |s: &str| KlabautermannPlugin::from_args(&args(s), Game::Uhrwerk, 2);
        assert!(read("game --floor 3").is_ok_and(|p| p.is_none()));
        assert!(
            read("game --clumsy leaner:12 --clumsy-seconds 5").is_ok_and(|p| p.is_some_and(|p| p
                .session
                == Session {
                    game: Game::Uhrwerk,
                    level: 2,
                    persona: Persona::Leaner,
                    seed: 12,
                    seconds: 5
                }))
        );
        assert!(read("game --clumsy").is_err());
        assert!(read("game --clumsy masher:x").is_err());
    }
}
