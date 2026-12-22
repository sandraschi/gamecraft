//! When to make a sound: the games' state in, a list of [`Cue`]s out.
//!
//! Kept free of Bevy audio so the rules are unit-tested everywhere; the `audio` feature
//! only maps each cue to a clip and plays it.

use crate::kodama::Valley;
use crate::maze::MazeRun;
use crate::nachtzug::{Dispatch, Phase};
use crate::uhrwerk::{Climb, Happened};
use gamecraft_sim::flock::FlockStats;
use gamecraft_sim::nachtzug::{Outcome, Pos};
use gamecraft_sim::rail::RailStats;

/// A sound a game wants to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cue {
    /// A hawk took a starling.
    Screech,
    /// The flare went off.
    Flare,
    /// The player won.
    Win,
    /// The player lost.
    Loss,
    /// The maze player stepped one cell.
    Step,
    /// The maze player walked into a wall.
    Bump,
    /// The tower clock's even ticks.
    Tick,
    /// The tower clock's odd ticks.
    Tock,
    /// A clutch engaged or released.
    Clutch,
    /// The tower clock unwound a tick.
    Unwind,
    /// A floor of the tower is done.
    Bell,
    /// A shrine woke.
    Shrine,
    /// A charm was set down or taken back.
    Charm,
    /// A train left.
    Whistle,
    /// A train arrived.
    Gong,
    /// A passing loop was laid or lifted.
    Clack,
}

/// Ticks between two hawk cries, so a feeding frenzy is a few cries, not a buzz.
const SCREECH_GAP_TICKS: u32 = 20;

/// What the murmuration listener has already heard.
#[derive(Debug, Clone, Copy)]
pub struct FlockEars {
    eaten: usize,
    flare_age: u32,
    last_screech: Option<u32>,
    over: bool,
}

impl Default for FlockEars {
    fn default() -> Self {
        Self {
            eaten: 0,
            flare_age: u32::MAX,
            last_screech: None,
            over: false,
        }
    }
}

impl FlockEars {
    /// Compare the world with what was heard last time and return the new cues.
    /// `flare_age` is the sim's steps since the last flare (it drops when one fires).
    pub fn listen(&mut self, stats: &FlockStats, flare_age: u32) -> Vec<Cue> {
        let mut cues = Vec::new();
        if stats.eaten > self.eaten {
            let quiet = self
                .last_screech
                .is_none_or(|t| stats.tick.saturating_sub(t) >= SCREECH_GAP_TICKS);
            if quiet {
                cues.push(Cue::Screech);
                self.last_screech = Some(stats.tick);
            }
            self.eaten = stats.eaten;
        }
        if flare_age < self.flare_age {
            cues.push(Cue::Flare);
        }
        self.flare_age = flare_age;
        if !self.over && (stats.won || stats.lost) {
            self.over = true;
            cues.push(if stats.won { Cue::Win } else { Cue::Loss });
        }
        cues
    }
}

/// What the maze listener has already heard.
#[derive(Debug, Clone, Copy, Default)]
pub struct MazeEars {
    moves: u32,
    bumps: u32,
    won: bool,
}

impl MazeEars {
    /// Compare the run with what was heard last time and return the new cues.
    pub fn listen(&mut self, run: &MazeRun) -> Vec<Cue> {
        let mut cues = Vec::new();
        if run.moves > self.moves {
            cues.push(Cue::Step);
        }
        if run.bumps > self.bumps {
            cues.push(Cue::Bump);
        }
        if run.won && !self.won {
            cues.push(Cue::Win);
        }
        self.moves = run.moves;
        self.bumps = run.bumps;
        self.won = run.won;
        cues
    }
}

/// What the clock tower listener has already heard.
#[derive(Debug, Clone, Copy, Default)]
pub struct UhrwerkEars {
    ticks: u32,
    won: bool,
}

impl UhrwerkEars {
    /// Call once a frame: `happened` holds the flags of the last tick only.
    pub fn listen(&mut self, climb: &Climb, happened: &Happened) -> Vec<Cue> {
        let mut cues = Vec::new();
        if happened.unwound {
            cues.push(Cue::Unwind);
        } else if happened.clutch {
            cues.push(Cue::Clutch);
        } else if climb.ticks > self.ticks {
            cues.push(if climb.ticks.is_multiple_of(2) {
                Cue::Tick
            } else {
                Cue::Tock
            });
        }
        if happened.floor_done {
            cues.push(Cue::Bell);
        }
        if climb.won && !self.won {
            cues.push(Cue::Win);
        }
        self.ticks = climb.ticks;
        self.won = climb.won;
        cues
    }
}

/// What the garden listener has already heard.
#[derive(Debug, Clone, Copy, Default)]
pub struct KodamaEars {
    index: usize,
    tick: u32,
    awake: usize,
    eaten: usize,
    charms: usize,
    last_screech: Option<u32>,
    over: bool,
}

impl KodamaEars {
    /// Compare the valley with what was heard last time and return the new cues.
    pub fn listen(&mut self, valley: &Valley) -> Vec<Cue> {
        let stats = valley.garden.stats();
        let charms = valley.garden.charms.len();
        if valley.index != self.index || stats.tick < self.tick {
            // a new valley or a new try: nothing of the old one counts
            *self = Self {
                index: valley.index,
                ..Self::default()
            };
        }
        let mut cues = Vec::new();
        if charms != self.charms {
            cues.push(Cue::Charm);
        }
        if stats.awake > self.awake {
            cues.push(Cue::Shrine);
        }
        if stats.eaten > self.eaten {
            let quiet = self
                .last_screech
                .is_none_or(|t| stats.tick.saturating_sub(t) >= SCREECH_GAP_TICKS);
            if quiet {
                cues.push(Cue::Screech);
                self.last_screech = Some(stats.tick);
            }
        }
        if !self.over && (stats.won || stats.lost) {
            self.over = true;
            cues.push(if stats.won { Cue::Win } else { Cue::Loss });
        }
        self.tick = stats.tick;
        self.awake = stats.awake;
        self.eaten = stats.eaten;
        self.charms = charms;
        cues
    }
}

/// What the night dispatcher has already heard.
#[derive(Debug, Clone, Default)]
pub struct NachtzugEars {
    night: (usize, u32),
    built: usize,
    pos: Vec<Pos>,
    over: bool,
}

impl NachtzugEars {
    /// Compare the night with what was heard last time and return the new cues, at most one
    /// of each kind: several trains leaving in one minute share a whistle.
    pub fn listen(&mut self, d: &Dispatch) -> Vec<Cue> {
        let mut cues = Vec::new();
        let night = (d.index, d.attempt);
        if night != self.night {
            *self = Self {
                night,
                built: d.built.len(),
                ..Self::default()
            };
        }
        if d.phase == Phase::Planning && d.built.len() != self.built {
            cues.push(Cue::Clack);
        }
        let moved = |from: fn(&Pos) -> bool, to: fn(&Pos) -> bool| {
            self.pos
                .iter()
                .zip(&d.night.pos)
                .any(|(a, b)| from(a) && to(b))
        };
        // the first departure of a train whistles; leaving a loop on the way does not
        if moved(
            |a| matches!(a, Pos::Waiting | Pos::At { i: 0, .. }),
            |b| matches!(b, Pos::On { .. }),
        ) {
            cues.push(Cue::Whistle);
        }
        if moved(
            |a| !matches!(a, Pos::Arrived(_)),
            |b| matches!(b, Pos::Arrived(_)),
        ) {
            cues.push(Cue::Gong);
        }
        let over = d.night.outcome != Outcome::Running;
        if over && !self.over {
            cues.push(if d.night.outcome == Outcome::Won {
                Cue::Win
            } else {
                Cue::Loss
            });
        }
        self.over = over;
        self.built = d.built.len();
        self.pos.clone_from(&d.night.pos);
        cues
    }
}

/// Seconds between two whistles (or two gongs) of the toy railway, so a timetable run at
/// sixty times real speed stays a railway and does not become an alarm.
const RAIL_GAP_S: f32 = 2.0;

/// What the toy railway listener has already heard.
#[derive(Debug, Clone, Copy, Default)]
pub struct RailEars {
    departures: u32,
    arrivals: u32,
    whistled: Option<f32>,
    rang: Option<f32>,
}

impl RailEars {
    /// Compare the timetable with what was heard last time; `now` is real seconds.
    pub fn listen(&mut self, stats: &RailStats, now: f32) -> Vec<Cue> {
        let quiet = |last: Option<f32>| last.is_none_or(|t| now - t >= RAIL_GAP_S);
        let mut cues = Vec::new();
        if stats.departures > self.departures && quiet(self.whistled) {
            cues.push(Cue::Whistle);
            self.whistled = Some(now);
        }
        if stats.arrivals > self.arrivals && quiet(self.rang) {
            cues.push(Cue::Gong);
            self.rang = Some(now);
        }
        self.departures = stats.departures;
        self.arrivals = stats.arrivals;
        cues
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(tick: u32, eaten: usize, won: bool, lost: bool) -> FlockStats {
        FlockStats {
            tick,
            alive: 100,
            eaten,
            in_roost: 0,
            needed: 85,
            won,
            lost,
        }
    }

    #[test]
    fn a_hawk_strike_screeches_once_per_burst() {
        let mut ears = FlockEars::default();
        assert_eq!(
            ears.listen(&stats(1, 0, false, false), u32::MAX),
            Vec::<Cue>::new()
        );
        assert_eq!(
            ears.listen(&stats(2, 3, false, false), u32::MAX),
            [Cue::Screech]
        );
        // more eaten right after: same burst, no second cry
        assert_eq!(
            ears.listen(&stats(5, 6, false, false), u32::MAX),
            Vec::<Cue>::new()
        );
        // a later strike cries again
        assert_eq!(
            ears.listen(&stats(60, 7, false, false), u32::MAX),
            [Cue::Screech]
        );
    }

    #[test]
    fn the_flare_whooshes_when_age_resets() {
        let mut ears = FlockEars::default();
        assert_eq!(
            ears.listen(&stats(1, 0, false, false), u32::MAX),
            Vec::<Cue>::new()
        );
        assert_eq!(ears.listen(&stats(2, 0, false, false), 0), [Cue::Flare]);
        assert_eq!(
            ears.listen(&stats(3, 0, false, false), 1),
            Vec::<Cue>::new()
        );
        assert_eq!(
            ears.listen(&stats(4, 0, false, false), 2),
            Vec::<Cue>::new()
        );
    }

    #[test]
    fn the_result_sounds_exactly_once() {
        let mut ears = FlockEars::default();
        assert_eq!(
            ears.listen(&stats(8, 0, false, false), u32::MAX),
            Vec::<Cue>::new()
        );
        assert_eq!(ears.listen(&stats(9, 0, true, false), u32::MAX), [Cue::Win]);
        assert_eq!(
            ears.listen(&stats(10, 0, true, false), u32::MAX),
            Vec::<Cue>::new()
        );
        let mut lost = FlockEars::default();
        assert_eq!(
            lost.listen(&stats(9, 0, false, true), u32::MAX),
            [Cue::Loss]
        );
    }

    #[test]
    fn the_maze_steps_bumps_and_wins() {
        let mut ears = MazeEars::default();
        let mut run = MazeRun::default();
        assert_eq!(ears.listen(&run), Vec::<Cue>::new());
        run.moves = 1;
        assert_eq!(ears.listen(&run), [Cue::Step]);
        run.bumps = 1;
        assert_eq!(ears.listen(&run), [Cue::Bump]);
        run.won = true;
        assert_eq!(ears.listen(&run), [Cue::Win]);
        assert_eq!(ears.listen(&run), Vec::<Cue>::new());
    }

    #[test]
    fn the_tower_ticks_tocks_and_rings() {
        let tower = crate::uhrwerk::Tower::standard();
        let mut climb = Climb::new(&tower, 0);
        let mut ears = UhrwerkEars::default();
        let still = Happened::default();
        assert_eq!(ears.listen(&climb, &still), Vec::<Cue>::new());
        climb.ticks = 1;
        assert_eq!(ears.listen(&climb, &still), [Cue::Tock]);
        assert_eq!(ears.listen(&climb, &still), Vec::<Cue>::new());
        climb.ticks = 2;
        assert_eq!(ears.listen(&climb, &still), [Cue::Tick]);
        climb.ticks = 3;
        let done = Happened {
            clutch: true,
            floor_done: true,
            ..Happened::default()
        };
        assert_eq!(ears.listen(&climb, &done), [Cue::Clutch, Cue::Bell]);
        // the next floor starts at zero ticks: no sound
        climb.ticks = 0;
        assert_eq!(ears.listen(&climb, &still), Vec::<Cue>::new());
        let back = Happened {
            unwound: true,
            ..Happened::default()
        };
        assert_eq!(ears.listen(&climb, &back), [Cue::Unwind]);
        climb.won = true;
        assert_eq!(ears.listen(&climb, &still), [Cue::Win]);
        assert_eq!(ears.listen(&climb, &still), Vec::<Cue>::new());
    }

    #[test]
    fn a_new_valley_forgets_the_old_one() {
        use gamecraft_sim::kodama::{Charm, CharmKind};
        let mut valley = Valley::new(0, Some(30));
        let mut ears = KodamaEars::default();
        assert_eq!(ears.listen(&valley), Vec::<Cue>::new());
        valley.garden.charms.push(Charm {
            kind: CharmKind::Lantern,
            x: 0.0,
            y: 0.0,
            dir: (1.0, 0.0),
        });
        assert_eq!(ears.listen(&valley), [Cue::Charm]);
        assert_eq!(ears.listen(&valley), Vec::<Cue>::new());
        let mut next = Valley::new(1, Some(30));
        next.garden.charms.clear();
        assert_eq!(ears.listen(&next), Vec::<Cue>::new());
    }

    #[test]
    fn a_night_clacks_whistles_and_rings_once_each() {
        let mut d = Dispatch::new(0, 0.25);
        let mut ears = NachtzugEars::default();
        assert_eq!(ears.listen(&d), Vec::<Cue>::new());
        d.built.push(0);
        assert_eq!(ears.listen(&d), [Cue::Clack]);
        d.phase = Phase::Running;
        d.night.pos.fill(Pos::At { i: 0, since: 0 });
        assert_eq!(ears.listen(&d), Vec::<Cue>::new());
        d.night.pos.fill(Pos::On {
            i: 0,
            done: 1,
            travel: 5,
        });
        assert_eq!(ears.listen(&d), [Cue::Whistle]);
        d.night.pos.fill(Pos::Arrived(9));
        d.night.outcome = Outcome::Won;
        assert_eq!(ears.listen(&d), [Cue::Gong, Cue::Win]);
        assert_eq!(ears.listen(&d), Vec::<Cue>::new());
    }

    #[test]
    fn a_fast_timetable_does_not_become_an_alarm() {
        let mut ears = RailEars::default();
        let mut stats = RailStats::default();
        let mut heard = 0;
        for frame in 0_u8..240 {
            stats.departures += 1;
            heard += ears.listen(&stats, f32::from(frame) / 60.0).len();
        }
        assert_eq!(heard, 2, "four seconds, one whistle every two");
    }
}
