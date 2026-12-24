//! Uhrwerk: climb a baroque clocktower floor by floor (logic; no renderer).
//!
//! The rules are `gamecraft_sim::clockwork`: every tick the apprentice acts, the
//! mechanisms step, and the apprentice must stand on something. The tower's clock
//! ticks on its own ([`TICK_SECONDS`]); the player's last key decides what the
//! apprentice does on the next tick (nothing pressed: wait). Space stops the clock to
//! think, Backspace winds it back one tick at a time. A tick that would drop the
//! apprentice into the shaft is not taken: the clock stops and unwinds it.
//!
//! Autoplay plays each floor's fewest-tick answer from the solver, so a correct game
//! climbs all twenty floors at par; the tests assert it.

use bevy::prelude::*;

use crate::campaign::{progress_dir, Campaign, Jump, LevelInfo, ResultWatch};
use gamecraft_sim::clockwork::{self, Action, Floor, Mode, Rules, State};

/// Printed once when the last floor is climbed; contains the catalog's win marker.
pub const WIN_MARKER: &str = "GameCraft: uhrwerk, the tower is wound";

/// Seconds per tick of the tower clock in play (autoplay runs at this pace too).
pub const TICK_SECONDS: f32 = 0.5;

/// Seconds the finished floor stays before the climb to the next one.
pub const FLOOR_PAUSE: f32 = 1.6;

/// The tower: every floor and, once worked out, its fewest-tick answer.
#[derive(Resource, Debug, Clone)]
pub struct Tower {
    /// Floors, bottom first.
    pub floors: Vec<Floor>,
    /// Wing name of each floor.
    pub wings: Vec<&'static str>,
    /// Solver answers, filled when a floor is first needed.
    pub answers: Vec<Option<Vec<Action>>>,
}

impl Tower {
    /// The twenty floors of `clockwork::floors()`.
    #[must_use]
    pub fn standard() -> Self {
        let floors = clockwork::floors();
        let wings = clockwork::WINGS
            .iter()
            .flat_map(|(name, _)| std::iter::repeat_n(*name, 4))
            .collect();
        let n = floors.len();
        Self {
            floors,
            wings,
            answers: vec![None; n],
        }
    }

    /// The answer for a floor (solved once, then remembered).
    pub fn answer(&mut self, i: usize) -> Option<Vec<Action>> {
        if self.answers.get(i).is_some_and(Option::is_none) {
            let a = self
                .floors
                .get(i)
                .and_then(|f| clockwork::solve(f, Rules::default()));
            if let Some(slot) = self.answers.get_mut(i) {
                *slot = a;
            }
        }
        self.answers.get(i).cloned().flatten()
    }
}

/// Where the climb is.
#[derive(Resource, Debug, Clone)]
pub struct Climb {
    /// Floor being played.
    pub floor: usize,
    /// Current state of that floor.
    pub state: State,
    /// Earlier states of this floor, for winding back.
    pub history: Vec<State>,
    /// Ticks used on this floor.
    pub ticks: u32,
    /// Ticks the clock unwound because a step would have dropped the apprentice.
    pub unwound: u32,
    /// Seconds since the floor was finished (`None` while playing).
    pub done_for: Option<f32>,
    /// Ticks each finished floor took.
    pub results: Vec<u32>,
    /// Every floor climbed.
    pub won: bool,
    /// Clock stopped (Space, or after an unwind).
    pub paused: bool,
    /// Seconds into the current tick (for smooth animation).
    pub tick_t: f32,
    /// The state before the last tick (for smooth animation).
    pub prev: State,
    /// Mechanism selected for the clutch.
    pub selected: usize,
}

impl Climb {
    pub(crate) fn new(tower: &Tower, floor: usize) -> Self {
        let state = tower
            .floors
            .get(floor)
            .map_or_else(|| tower.floors[0].initial(), Floor::initial);
        Self {
            floor,
            state,
            history: Vec::new(),
            ticks: 0,
            unwound: 0,
            done_for: None,
            results: Vec::new(),
            won: false,
            // humans start each floor with the clock stopped: a step taken then runs one tick
            paused: true,
            tick_t: 0.0,
            prev: state,
            selected: 0,
        }
    }
}

/// The player's choice for the next tick (cleared when it is used).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NextAction(pub Option<Action>);

/// Autoplay: the answer being played on this floor.
#[derive(Resource, Debug, Clone, Default)]
pub struct UhrwerkAutoplay {
    queue: Vec<Action>,
    next: usize,
    /// Floors played at par so far.
    pub at_par: u32,
}

/// Events for sound and effects: something happened on the last tick.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Happened {
    /// A clutch was engaged or released.
    pub clutch: bool,
    /// The clock unwound a tick.
    pub unwound: bool,
    /// A floor was finished.
    pub floor_done: bool,
}

/// Seconds per tick of the tower clock in this run.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Pace(pub f32);

/// Rules of Uhrwerk.
#[derive(Debug, Clone)]
pub struct UhrwerkLogicPlugin {
    /// Play the solver's answers.
    pub autoplay: bool,
    /// Floor to start on.
    pub start_floor: usize,
    /// Seconds per tick ([`TICK_SECONDS`] in play).
    pub tick_seconds: f32,
}

impl Plugin for UhrwerkLogicPlugin {
    fn build(&self, app: &mut App) {
        let mut tower = Tower::standard();
        let start = self.start_floor.min(tower.floors.len().saturating_sub(1));
        // the panel shows the par while the floor is being climbed
        tower.answer(start);
        let climb = Climb::new(&tower, start);
        let campaign = campaign(&tower, self.autoplay);
        if self.autoplay {
            let queue = tower.answer(start).unwrap_or_default();
            app.insert_resource(UhrwerkAutoplay {
                queue,
                next: 0,
                at_par: 0,
            });
        }
        app.insert_resource(tower)
            .insert_resource(climb)
            .insert_resource(campaign)
            .init_resource::<Jump>()
            .insert_resource(Pace(self.tick_seconds.max(0.05)))
            .init_resource::<NextAction>()
            .init_resource::<Happened>()
            .add_systems(
                Update,
                (advance_clock, next_floor, follow_campaign)
                    .chain()
                    .after(crate::Controls),
            );
    }
}

/// Run one tick: take the queued action (or wait), step the floor, or unwind.
#[allow(clippy::single_match_else)]
pub fn tick_once(tower: &Tower, climb: &mut Climb, action: Action, happened: &mut Happened) {
    let Some(floor) = tower.floors.get(climb.floor) else {
        return;
    };
    let tried = floor.step(&climb.state, action);
    // a bad step falls back to waiting; if even waiting drops you, the clock unwinds
    let next = tried.or_else(|| floor.step(&climb.state, Action::Wait));
    climb.prev = climb.state;
    match next {
        Some(n) => {
            climb.history.push(climb.state);
            climb.state = n;
            climb.ticks += 1;
            happened.clutch = matches!(action, Action::Clutch(..)) && tried.is_some();
            if floor.won(&n) {
                climb.done_for = Some(0.0);
                climb.results.push(climb.ticks);
                happened.floor_done = true;
                println!(
                    "GameCraft: floor {} {} in {} ticks (par {})",
                    climb.floor + 1,
                    floor.name,
                    climb.ticks,
                    tower
                        .answers
                        .get(climb.floor)
                        .cloned()
                        .flatten()
                        .map_or(0, |a| a.len())
                );
            }
        }
        None => {
            climb.unwound += 1;
            happened.unwound = true;
            if let Some(p) = climb.history.pop() {
                climb.state = p;
                climb.ticks = climb.ticks.saturating_sub(1);
            }
            climb.paused = true;
        }
    }
}

/// Wind back one tick (Backspace).
pub fn wind_back(climb: &mut Climb) {
    if climb.done_for.is_some() {
        return;
    }
    if let Some(p) = climb.history.pop() {
        climb.prev = climb.state;
        climb.state = p;
        climb.ticks = climb.ticks.saturating_sub(1);
        climb.tick_t = 0.0;
    }
}

/// The tower clock: every [`TICK_SECONDS`] one tick, with the player's or autoplay's action.
#[allow(clippy::needless_pass_by_value)]
fn advance_clock(
    time: Res<Time>,
    pace: Res<Pace>,
    tower: Res<Tower>,
    mut climb: ResMut<Climb>,
    mut next: ResMut<NextAction>,
    mut auto: Option<ResMut<UhrwerkAutoplay>>,
    mut happened: ResMut<Happened>,
) {
    *happened = Happened::default();
    if climb.won || climb.done_for.is_some() {
        return;
    }
    if climb.paused && auto.is_none() {
        // a step taken while paused runs one tick at once
        if let Some(a) = next.0.take() {
            tick_once(&tower, &mut climb, a, &mut happened);
            climb.tick_t = 0.0;
        }
        return;
    }
    climb.tick_t += time.delta_secs();
    if climb.tick_t < pace.0 {
        return;
    }
    climb.tick_t -= pace.0;
    let action = match auto.as_mut() {
        Some(a) => {
            let act = a.queue.get(a.next).copied().unwrap_or(Action::Wait);
            a.next += 1;
            act
        }
        None => next.0.take().unwrap_or(Action::Wait),
    };
    tick_once(&tower, &mut climb, action, &mut happened);
    if climb.paused && auto.is_some() {
        climb.paused = false;
    }
}

/// After a finished floor: pause, then the next floor (or the win).
#[allow(clippy::needless_pass_by_value)]
fn next_floor(
    time: Res<Time>,
    mut tower: ResMut<Tower>,
    mut climb: ResMut<Climb>,
    mut auto: Option<ResMut<UhrwerkAutoplay>>,
) {
    let Some(t) = climb.done_for else { return };
    if climb.won {
        return;
    }
    let t = t + time.delta_secs();
    climb.done_for = Some(t);
    if t < FLOOR_PAUSE {
        return;
    }
    let par = tower.answer(climb.floor).map_or(0, |a| a.len());
    if let Some(a) = auto.as_mut() {
        if usize::try_from(climb.ticks).unwrap_or(usize::MAX) == par {
            a.at_par += 1;
        }
    }
    let nf = climb.floor + 1;
    if nf >= tower.floors.len() {
        climb.won = true;
        let at_par = auto.as_ref().map_or(0, |a| a.at_par);
        println!(
            "{WIN_MARKER}: {} floors climbed in {} ticks{}",
            tower.floors.len(),
            climb.results.iter().sum::<u32>(),
            if auto.is_some() {
                format!(", {at_par} at par")
            } else {
                String::new()
            }
        );
        return;
    }
    tower.answer(nf);
    let results = std::mem::take(&mut climb.results);
    let selected = 0;
    *climb = Climb {
        results,
        selected,
        ..Climb::new(&tower, nf)
    };
    if let Some(a) = auto.as_mut() {
        a.queue = tower.answer(nf).unwrap_or_default();
        a.next = 0;
    }
}

/// The map's view of the tower: twenty floors in five wings. Autoplay and tests
/// keep progress in memory only.
fn campaign(tower: &Tower, autoplay: bool) -> Campaign {
    let levels = tower
        .wings
        .iter()
        .enumerate()
        .map(|(i, wing)| LevelInfo {
            name: tower
                .floors
                .get(i)
                .map_or_else(|| format!("Floor {}", i + 1), |f| f.name.clone()),
            chapter: (*wing).to_string(),
        })
        .collect();
    let dir = if autoplay || cfg!(test) {
        None
    } else {
        progress_dir()
    };
    Campaign::new("uhrwerk", "Uhrwerk", "ticks", levels).saved_in(dir)
}

/// Keep the map in step: record each floor won (ticks against the solver's par),
/// load a floor picked on the map, and follow the floor in hand.
#[allow(clippy::needless_pass_by_value)]
fn follow_campaign(
    mut tower: ResMut<Tower>,
    mut climb: ResMut<Climb>,
    mut campaign: ResMut<Campaign>,
    mut jump: ResMut<Jump>,
    mut watch: Local<ResultWatch>,
) {
    if watch.grew(climb.results.len()) {
        if let Some(&ticks) = climb.results.last() {
            let floor = climb.floor;
            let par = tower
                .answer(floor)
                .map(|a| u32::try_from(a.len()).unwrap_or(u32::MAX));
            campaign.record(floor, ticks, par);
        }
    }
    if let Some(floor) = jump.0.take() {
        if floor < tower.floors.len() {
            tower.answer(floor);
            let results = std::mem::take(&mut climb.results);
            *climb = Climb {
                results,
                ..Climb::new(&tower, floor)
            };
        }
    }
    if campaign.current != climb.floor {
        campaign.current = climb.floor;
    }
}

/// Clutch action for the selected mechanism: toggle hold, or toggle backwards.
#[must_use]
pub fn clutch_toggle(climb: &Climb, back: bool) -> Action {
    let m = climb.selected;
    let current = climb.state.mode.get(m).copied().unwrap_or(Mode::Run);
    let want = match (back, current) {
        (false, Mode::Hold) | (true, Mode::Back) => Mode::Run,
        (false, _) => Mode::Hold,
        (true, _) => Mode::Back,
    };
    Action::Clutch(m, want)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn app(autoplay: bool) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .add_plugins(UhrwerkLogicPlugin {
                autoplay,
                start_floor: 0,
                tick_seconds: TICK_SECONDS,
            });
        app
    }

    #[test]
    fn every_floor_has_an_answer_that_replays() {
        let mut tower = Tower::standard();
        assert_eq!(tower.floors.len(), 20);
        for i in 0..tower.floors.len() {
            let a = tower.answer(i);
            assert!(a.is_some(), "floor {} has no answer", i + 1);
            let states =
                clockwork::replay(&tower.floors[i], &a.unwrap_or_default()).unwrap_or_default();
            assert!(
                states.last().is_some_and(|s| tower.floors[i].won(s)),
                "floor {} answer does not reach the stair",
                i + 1
            );
        }
    }

    #[test]
    fn autoplay_climbs_the_whole_tower_at_par() {
        let mut app = app(true);
        for _ in 0..20_000 {
            app.update();
            if app.world().resource::<Climb>().won {
                break;
            }
        }
        let climb = app.world().resource::<Climb>();
        assert!(climb.won, "stuck on floor {}", climb.floor + 1);
        assert_eq!(app.world().resource::<UhrwerkAutoplay>().at_par, 20);
        assert_eq!(climb.unwound, 0);
    }

    #[test]
    fn the_par_is_known_while_a_person_climbs() {
        let mut app = app(false);
        app.update();
        assert!(app.world().resource::<Tower>().answers[0].is_some());
        app.world_mut().resource_mut::<Jump>().0 = Some(6);
        app.update();
        assert_eq!(app.world().resource::<Climb>().floor, 6);
        assert!(app.world().resource::<Tower>().answers[6].is_some());
    }

    #[test]
    fn waiting_into_the_shaft_unwinds_instead() {
        let tower = Tower::standard();
        let mut climb = Climb::new(&tower, 0);
        let mut happened = Happened::default();
        // walk east until a step is refused; the clock never leaves the apprentice in the shaft
        for _ in 0..40 {
            tick_once(&tower, &mut climb, Action::Step(1, 0), &mut happened);
            let f = &tower.floors[0];
            assert!(f.walkable(climb.state.x, climb.state.y, &climb.state));
        }
    }
}
