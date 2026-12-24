//! Nachtzug on Bevy: twenty nights of `gamecraft_sim::nachtzug`, planned and then
//! run minute by minute.
//!
//! Each night starts in planning: the player picks line points and builds passing
//! loops within the budget, then starts the night. The timetable then runs at
//! [`Dispatch::pace`] seconds per minute. A lost night goes back to planning with
//! the loops kept; a won night moves on. With [`NachtzugAutoplay`] the solver's
//! answer is built loop by loop and run. The logic spawns no entities, so tests run
//! it under `MinimalPlugins`.

#![allow(clippy::cast_precision_loss)]

use bevy::prelude::*;
use gamecraft_sim::nachtzug::{clock, nights, Level, Night, Outcome, CHAPTERS};

use crate::campaign::{progress_dir, Campaign, Jump, LevelInfo, ResultWatch};

/// Printed once when the last night is run with every train on time.
pub const WIN_MARKER: &str = "GameCraft: nachtzug, every train ran on time";
/// Printed when autoplay loses a night (a gate failure).
pub const LOSS_MARKER: &str = "GameCraft: nachtzug, a night was lost";

/// Seconds a finished night stays on screen.
pub const NIGHT_PAUSE: f32 = 3.0;
/// Seconds between the loops autoplay builds.
pub const BUILD_PACE: f32 = 0.5;

/// Where the night is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    /// Building loops.
    Planning,
    /// Trains running.
    Running,
    /// Night over; seconds since.
    Over(f32),
}

/// The campaign and the night in hand.
#[derive(Resource, Debug, Clone)]
pub struct Dispatch {
    /// All nights with the solver's answers.
    pub nights: Vec<(Level, Vec<usize>)>,
    /// Night being played.
    pub index: usize,
    /// Planning, running or over.
    pub phase: Phase,
    /// Loops chosen (node ids).
    pub built: Vec<usize>,
    /// The night (a dry night before it starts).
    pub night: Night,
    /// Site the cursor is on (index into the level's sites, sorted west to east).
    pub cursor: usize,
    /// Sites sorted west to east.
    pub order: Vec<usize>,
    /// Seconds per minute of the night.
    pub pace: f32,
    /// Seconds into the current minute.
    pub frac: f32,
    /// Attempts on this night.
    pub attempt: u32,
    /// Loops used on each night won.
    pub results: Vec<usize>,
    /// Every night won.
    pub won: bool,
    /// Autoplay lost a night.
    pub failed: bool,
    /// Autoplay timer.
    pub build_t: f32,
}

impl Dispatch {
    /// Start the campaign at a night.
    #[must_use]
    pub fn new(start: usize, pace: f32) -> Self {
        let nights = nights();
        let index = start.min(nights.len() - 1);
        let night = Night::new(nights[index].0.clone(), &[]);
        let order = sorted_sites(&nights[index].0);
        Self {
            nights,
            index,
            phase: Phase::Planning,
            built: Vec::new(),
            night,
            cursor: 0,
            order,
            pace: pace.max(0.001),
            frac: 0.0,
            attempt: 1,
            results: Vec::new(),
            won: false,
            failed: false,
            build_t: 0.0,
        }
    }

    /// The level in hand.
    #[must_use]
    pub fn level(&self) -> &Level {
        &self.nights[self.index].0
    }

    /// The solver's par for this night.
    #[must_use]
    pub fn par(&self) -> usize {
        self.nights[self.index].1.len()
    }

    /// Build or remove the loop under the cursor (planning only, within budget).
    pub fn toggle(&mut self) {
        if self.phase != Phase::Planning {
            return;
        }
        let Some(&site) = self.order.get(self.cursor) else {
            return;
        };
        if let Some(k) = self.built.iter().position(|&b| b == site) {
            self.built.remove(k);
        } else if self.built.len() < self.level().budget {
            self.built.push(site);
        }
        self.night = Night::new(self.level().clone(), &self.built);
    }

    /// Move the cursor along the sites.
    pub fn step_cursor(&mut self, by: i32) {
        let n = self.order.len().max(1);
        let c = i64::try_from(self.cursor).unwrap_or(0) + i64::from(by);
        self.cursor = usize::try_from(c.rem_euclid(i64::try_from(n).unwrap_or(1))).unwrap_or(0);
    }

    /// Start the night with the loops built.
    pub fn start(&mut self) {
        if self.phase == Phase::Planning {
            self.night = Night::new(self.level().clone(), &self.built);
            self.phase = Phase::Running;
            self.frac = 0.0;
        }
    }

    fn load(&mut self, index: usize) {
        self.index = index;
        self.order = sorted_sites(&self.nights[index].0);
        self.built.clear();
        self.cursor = 0;
        self.night = Night::new(self.nights[index].0.clone(), &[]);
        self.phase = Phase::Planning;
        self.attempt = 1;
        self.build_t = 0.0;
    }
}

fn sorted_sites(level: &Level) -> Vec<usize> {
    let mut s = level.sites.clone();
    s.sort_by(|&a, &b| level.net.nodes[a].x.total_cmp(&level.net.nodes[b].x));
    s
}

/// Marker: the solver's answer is built and run.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct NachtzugAutoplay;

/// Rules of Nachtzug.
#[derive(Debug, Clone, Copy)]
pub struct NachtzugLogicPlugin {
    /// Build and run the solver's answers.
    pub autoplay: bool,
    /// Night to start on (0 to 19).
    pub start: usize,
    /// Seconds per minute of the night.
    pub pace: f32,
}

impl Default for NachtzugLogicPlugin {
    fn default() -> Self {
        Self {
            autoplay: false,
            start: 0,
            pace: 0.25,
        }
    }
}

impl Plugin for NachtzugLogicPlugin {
    fn build(&self, app: &mut App) {
        let dispatch = Dispatch::new(self.start, self.pace);
        let campaign = campaign(&dispatch, self.autoplay);
        app.insert_resource(dispatch)
            .insert_resource(campaign)
            .init_resource::<Jump>()
            .add_systems(
                Update,
                (autoplay, run_night, after_night, follow_campaign)
                    .chain()
                    .after(crate::Controls),
            );
        if self.autoplay {
            app.insert_resource(NachtzugAutoplay);
        }
    }
}

/// The map's view: twenty nights in five chapters, par from the solver. Autoplay
/// and tests keep progress in memory only.
fn campaign(d: &Dispatch, autoplay: bool) -> Campaign {
    let levels = d
        .nights
        .iter()
        .map(|(l, _)| LevelInfo {
            name: l.name.to_string(),
            chapter: CHAPTERS
                .get(l.chapter)
                .copied()
                .unwrap_or("Network")
                .to_string(),
        })
        .collect();
    let dir = if autoplay || cfg!(test) {
        None
    } else {
        progress_dir()
    };
    Campaign::new("nachtzug", "Nachtzug", "loops", levels).saved_in(dir)
}

/// Keep the map in step: record each night won (loops against par), load a
/// night picked on the map, and follow the night in hand.
#[allow(clippy::needless_pass_by_value)]
fn follow_campaign(
    mut d: ResMut<Dispatch>,
    mut campaign: ResMut<Campaign>,
    mut jump: ResMut<Jump>,
    mut watch: Local<ResultWatch>,
) {
    if watch.grew(d.results.len()) {
        if let Some(&loops) = d.results.last() {
            let par = u32::try_from(d.par()).ok();
            let index = d.index;
            campaign.record(index, u32::try_from(loops).unwrap_or(u32::MAX), par);
        }
    }
    if let Some(i) = jump.0.take() {
        if i < d.nights.len() {
            d.won = false;
            d.failed = false;
            d.load(i);
        }
    }
    if campaign.current != d.index {
        campaign.current = d.index;
    }
}

/// Autoplay: build the answer's loops one by one, then start.
fn autoplay(time: Res<Time>, mut d: ResMut<Dispatch>, auto: Option<Res<NachtzugAutoplay>>) {
    if auto.is_none() || d.phase != Phase::Planning || d.won || d.failed {
        return;
    }
    d.build_t += time.delta_secs();
    if d.build_t < BUILD_PACE {
        return;
    }
    d.build_t = 0.0;
    let answer = d.nights[d.index].1.clone();
    if let Some(&next) = answer.iter().find(|a| !d.built.contains(a)) {
        if let Some(c) = d.order.iter().position(|&s| s == next) {
            d.cursor = c;
            d.toggle();
        }
    } else {
        d.start();
    }
}

fn run_night(time: Res<Time>, mut d: ResMut<Dispatch>, auto: Option<Res<NachtzugAutoplay>>) {
    if d.phase != Phase::Running {
        return;
    }
    d.frac += time.delta_secs();
    while d.frac >= d.pace && d.night.outcome == Outcome::Running {
        d.frac -= d.pace;
        d.night.step();
    }
    let outcome = d.night.outcome;
    if outcome == Outcome::Running {
        return;
    }
    d.phase = Phase::Over(0.0);
    let i = d.index;
    let name = d.level().name;
    match outcome {
        Outcome::Won => {
            let loops = d.built.len();
            let par = d.par();
            let end = clock(d.night.minute);
            println!(
                "GameCraft: night {} {name}: {loops} loops (par {par}), every train on time, last in at {end}",
                i + 1
            );
            d.results.push(loops);
        }
        Outcome::Late(t) => {
            let train = d.level().services[t].name.clone();
            if auto.is_some() {
                println!("{LOSS_MARKER}: night {} {name}, {train} late", i + 1);
                d.failed = true;
            } else {
                println!("GameCraft: {train} is late; the night begins again");
            }
        }
        Outcome::Blocked | Outcome::Running => {
            if auto.is_some() {
                println!(
                    "{LOSS_MARKER}: night {} {name}, trains blocked each other",
                    i + 1
                );
                d.failed = true;
            } else {
                println!("GameCraft: trains blocked each other on {name}; the night begins again");
            }
        }
    }
}

fn after_night(time: Res<Time>, mut d: ResMut<Dispatch>) {
    let Phase::Over(t) = d.phase else { return };
    if d.won || d.failed {
        return;
    }
    let t = t + time.delta_secs();
    d.phase = Phase::Over(t);
    if t < NIGHT_PAUSE {
        return;
    }
    if d.night.outcome == Outcome::Won {
        if d.index + 1 >= d.nights.len() {
            d.won = true;
            let loops: usize = d.results.iter().sum();
            let par: usize = d.nights.iter().map(|n| n.1.len()).sum();
            println!(
                "{WIN_MARKER}: {} nights, {} trains, {loops} loops built (par {par})",
                d.nights.len(),
                d.nights.iter().map(|n| n.0.services.len()).sum::<usize>()
            );
            return;
        }
        let next = d.index + 1;
        d.load(next);
    } else {
        // back to planning, loops kept
        d.night = Night::new(d.level().clone(), &d.built);
        d.phase = Phase::Planning;
        d.attempt += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn headless(plugin: NachtzugLogicPlugin) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f64(0.1),
            ))
            .add_plugins(plugin);
        app
    }

    #[test]
    fn the_budget_limits_loops() {
        let mut d = Dispatch::new(0, 0.1);
        for c in 0..d.order.len() {
            d.cursor = c;
            d.toggle();
        }
        assert_eq!(d.built.len(), d.level().budget);
        let first = d.built.first().copied().unwrap_or(0);
        d.cursor = d.order.iter().position(|&s| s == first).unwrap_or(0);
        d.toggle();
        assert!(d.built.len() < d.level().budget);
    }

    #[test]
    fn autoplay_wins_the_first_chapter() {
        let mut app = headless(NachtzugLogicPlugin {
            autoplay: true,
            start: 0,
            pace: 0.01,
        });
        for _ in 0..20_000 {
            app.update();
            let d = app.world().resource::<Dispatch>();
            if d.index >= 4 || d.failed {
                break;
            }
        }
        let d = app.world().resource::<Dispatch>();
        assert!(!d.failed, "autoplay lost night {}", d.index + 1);
        assert_eq!(d.index, 4);
        assert_eq!(d.results.len(), 4);
    }

    #[test]
    fn with_no_loops_the_first_night_is_lost_and_planning_returns() {
        let mut app = headless(NachtzugLogicPlugin {
            autoplay: false,
            start: 0,
            pace: 0.01,
        });
        app.world_mut().resource_mut::<Dispatch>().start();
        for _ in 0..5_000 {
            app.update();
            if app.world().resource::<Dispatch>().attempt > 1 {
                break;
            }
        }
        let d = app.world().resource::<Dispatch>();
        assert_eq!(d.attempt, 2);
        assert_eq!(d.phase, Phase::Planning);
        assert_eq!(d.index, 0);
    }
}
