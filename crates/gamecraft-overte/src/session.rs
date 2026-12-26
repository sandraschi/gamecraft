//! One shared game of Uhrwerk: whoever is in the world plays the same apprentice.
//!
//! The rules are `gamecraft_sim::clockwork`; this adds the clock, the undo history and
//! what a click means, exactly as the desktop game has them.

use gamecraft_sim::clockwork::{floors, solve, Action, Floor, Rules, State};

/// What the last change sounds like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The clock moved on.
    Tick,
    /// The apprentice would have fallen: the clock went back a tick and stopped.
    Unwound,
    /// The floor is done.
    Won,
    /// Clock switched, wound back or started again: nothing to hear.
    Quiet,
}

/// Seconds a finished floor stays before the next one.
const PAUSE_S: f32 = 6.0;

/// The game in progress.
#[derive(Debug, Clone)]
pub struct Session {
    floors: Vec<Floor>,
    /// Index of the floor being played.
    pub index: usize,
    /// Where everything was before the last change.
    pub prev: State,
    /// Where everything is.
    pub now: State,
    /// Ticks taken on this floor.
    pub ticks: u32,
    /// Fewest ticks that finish this floor.
    pub par: usize,
    /// Is the clock running by itself?
    pub running: bool,
    /// Seconds per tick.
    pub pace: f32,
    /// After a finished floor: on to the next, or the same one again?
    pub climbs: bool,
    history: Vec<State>,
    queued: Option<Action>,
    clock: f32,
    done_for: Option<f32>,
}

impl Session {
    /// Start on a floor. Only floors without clutches can be played in the world so far.
    ///
    /// # Errors
    ///
    /// Returns why the floor cannot be played.
    pub fn new(index: usize, pace: f32) -> Result<Self, String> {
        let floors: Vec<Floor> = floors()
            .into_iter()
            .take_while(|f| f.clutches == 0)
            .collect();
        let Some(floor) = floors.get(index) else {
            return Err(format!(
                "floor {} needs clutches, which the world has no control for yet; choose 1 to {}",
                index + 1,
                floors.len()
            ));
        };
        let now = floor.initial();
        let mut s = Self {
            index,
            prev: now,
            now,
            ticks: 0,
            par: 0,
            running: false,
            pace: pace.clamp(0.3, 10.0),
            climbs: false,
            history: Vec::new(),
            queued: None,
            clock: 0.0,
            done_for: None,
            floors,
        };
        s.enter(index);
        Ok(s)
    }

    /// The floor being played.
    #[must_use]
    pub fn floor(&self) -> &Floor {
        &self.floors[self.index]
    }

    /// Has this floor been finished?
    #[must_use]
    pub fn done(&self) -> bool {
        self.done_for.is_some()
    }

    fn enter(&mut self, index: usize) {
        self.index = index;
        self.par = solve(self.floor(), Rules::default()).map_or(0, |a| a.len());
        self.restart();
    }

    /// Back to the start of the floor, clock stopped.
    pub fn restart(&mut self) -> Event {
        self.now = self.floor().initial();
        self.prev = self.now;
        self.ticks = 0;
        self.running = false;
        self.history.clear();
        self.queued = None;
        self.clock = 0.0;
        self.done_for = None;
        Event::Quiet
    }

    /// Start or stop the clock.
    pub fn toggle(&mut self) -> Event {
        if !self.done() {
            self.running = !self.running;
            self.clock = 0.0;
        }
        Event::Quiet
    }

    /// Take back one tick and stop the clock.
    pub fn wind_back(&mut self) -> Option<Event> {
        if self.done() {
            return None;
        }
        self.prev = self.now;
        self.now = self.history.pop()?;
        self.ticks = self.ticks.saturating_sub(1);
        self.running = false;
        self.queued = None;
        Some(Event::Quiet)
    }

    /// A visitor pointed at a cell: the apprentice takes one step that way, or waits a tick
    /// if it was pointed at itself. With the clock stopped the tick happens now, otherwise
    /// at the next one.
    pub fn point(&mut self, x: i32, y: i32) -> Option<Event> {
        if self.done() {
            return None;
        }
        let (dx, dy) = (x - self.now.x, y - self.now.y);
        let action = if dx == 0 && dy == 0 {
            Action::Wait
        } else if dx.abs() >= dy.abs() {
            Action::Step(dx.signum(), 0)
        } else {
            Action::Step(0, dy.signum())
        };
        if self.running {
            self.queued = Some(action);
            return None;
        }
        // with the clock stopped, a step into the void is a mis-click and costs nothing
        if action != Action::Wait && self.floor().step(&self.now, action).is_none() {
            return None;
        }
        Some(self.tick(action))
    }

    /// Let `dt` seconds pass.
    pub fn advance(&mut self, dt: f32) -> Option<Event> {
        if let Some(t) = self.done_for {
            self.done_for = Some(t + dt);
            if t + dt >= PAUSE_S {
                let next = self.index + usize::from(self.climbs);
                self.enter(next % self.floors.len());
                return Some(Event::Quiet);
            }
            return None;
        }
        if !self.running {
            return None;
        }
        self.clock += dt;
        if self.clock < self.pace {
            return None;
        }
        // a stalled host must not fire a burst of ticks when it wakes
        self.clock = (self.clock - self.pace).min(self.pace * 0.5);
        let action = self.queued.take().unwrap_or(Action::Wait);
        Some(self.tick(action))
    }

    fn tick(&mut self, action: Action) -> Event {
        let floor = &self.floors[self.index];
        let next = floor
            .step(&self.now, action)
            .or_else(|| floor.step(&self.now, Action::Wait));
        self.prev = self.now;
        if let Some(next) = next {
            self.history.push(self.now);
            self.now = next;
            self.ticks += 1;
            if floor.won(&self.now) {
                self.done_for = Some(0.0);
                self.running = false;
                return Event::Won;
            }
            return Event::Tick;
        }
        if let Some(back) = self.history.pop() {
            self.now = back;
            self.ticks = self.ticks.saturating_sub(1);
        }
        self.running = false;
        self.queued = None;
        Event::Unwound
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(index: usize) -> Session {
        match Session::new(index, 1.0) {
            Ok(s) => s,
            Err(why) => unreachable!("{why}"),
        }
    }

    /// Point the way a solver action goes.
    fn follow(s: &mut Session, a: Action) -> Option<Event> {
        let (dx, dy) = if let Action::Step(dx, dy) = a {
            (dx, dy)
        } else {
            (0, 0)
        };
        s.point(s.now.x + dx, s.now.y + dy)
    }

    #[test]
    fn every_floor_offered_can_be_won_by_pointing() {
        let count = session(0).floors.len();
        assert!(count >= 1);
        for i in 0..count {
            let mut s = session(i);
            s.climbs = true;
            let answer = solve(s.floor(), Rules::default()).unwrap_or_default();
            let mut last = None;
            for a in &answer {
                last = follow(&mut s, *a);
            }
            assert_eq!(last, Some(Event::Won), "floor {}", i + 1);
            assert_eq!(s.ticks as usize, s.par);
            // then the next floor, or the first again after the last
            assert_eq!(s.advance(PAUSE_S + 0.1), Some(Event::Quiet));
            assert_eq!(s.index, (i + 1) % count);
            assert_eq!(s.ticks, 0);
        }
    }

    #[test]
    fn a_running_clock_takes_the_queued_step() {
        let mut s = session(0);
        let answer = solve(s.floor(), Rules::default()).unwrap_or_default();
        s.toggle();
        for a in answer {
            assert_eq!(follow(&mut s, a), None, "the clock decides when");
            assert_eq!(s.advance(0.4), None);
            assert!(s.advance(0.61).is_some());
        }
        assert!(s.done());
    }

    #[test]
    fn a_stopped_clock_ignores_a_step_into_the_shaft() {
        let mut s = session(0);
        let before = s.now;
        let floor = s.floor().clone();
        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
            if floor.step(&before, Action::Step(dx, dy)).is_none() {
                assert_eq!(s.point(before.x + dx, before.y + dy), None);
                assert_eq!((s.now, s.ticks), (before, 0));
            }
        }
    }

    #[test]
    fn without_climbing_the_same_floor_starts_again() {
        let mut s = session(0);
        for a in solve(s.floor(), Rules::default()).unwrap_or_default() {
            let _ = follow(&mut s, a);
        }
        assert!(s.done());
        assert_eq!(s.advance(PAUSE_S + 0.1), Some(Event::Quiet));
        assert_eq!((s.index, s.ticks, s.done()), (0, 0, false));
    }

    #[test]
    fn winding_back_undoes_a_tick() {
        let mut s = session(0);
        assert_eq!(s.wind_back(), None);
        let start = s.now;
        assert!(s.point(start.x, start.y).is_some());
        assert_eq!(s.ticks, 1);
        assert_eq!(s.wind_back(), Some(Event::Quiet));
        assert_eq!((s.now, s.ticks), (start, 0));
    }

    #[test]
    fn floors_with_clutches_are_refused() {
        assert!(Session::new(19, 1.0).is_err());
        assert!(Session::new(99, 1.0).is_err());
    }
}
