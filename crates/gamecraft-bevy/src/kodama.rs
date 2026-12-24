//! Kodama on Bevy: the four-season campaign from `gamecraft_sim::kodama`, stepped at
//! 60 Hz in `FixedUpdate` (times a speed factor for demos and gates).
//!
//! The logic plugin keeps the campaign in one resource ([`Valley`]) and spawns no
//! entities, so tests run it under `MinimalPlugins`. Player input arrives as the
//! [`Spirit`] resource: where the spirit hovers and the order queued for the next step.
//! With [`KodamaAutoplay`] the sim's scripted spirit plays instead.
#![allow(clippy::cast_precision_loss)]

use bevy::prelude::*;

use crate::campaign::{progress_dir, Campaign, Jump, LevelInfo, ResultWatch};
use gamecraft_sim::kodama::{autopilot, levels, Garden, Level, Order};

/// Printed once when the last shrine of the last valley wakes.
pub const WIN_MARKER: &str = "GameCraft: kodama, the forest is awake";
/// Printed when autoplay loses a valley (a gate failure).
pub const LOSS_MARKER: &str = "GameCraft: kodama, night fell on";

/// Seconds a finished valley stays on screen before the next.
pub const VALLEY_PAUSE: f32 = 2.5;

/// The campaign.
#[derive(Resource, Debug, Clone)]
pub struct Valley {
    /// All valleys, season by season.
    pub levels: Vec<Level>,
    /// Valley being played.
    pub index: usize,
    /// Its live simulation.
    pub garden: Garden,
    /// Steps each finished valley took.
    pub results: Vec<u32>,
    /// Attempts on the current valley.
    pub attempt: u32,
    /// Seconds since the valley ended (`None` while it runs).
    pub ended_for: Option<f32>,
    /// Every valley awake.
    pub won: bool,
    /// Autoplay lost a valley: the run is over.
    pub failed: bool,
    /// Creatures per valley (`None`: the season's full number).
    pub count: Option<usize>,
}

impl Valley {
    fn garden(level: &Level, count: Option<usize>) -> Garden {
        match count {
            Some(n) => Garden::with_count(level.clone(), n),
            None => Garden::new(level.clone()),
        }
    }

    /// Start the campaign at a valley.
    #[must_use]
    pub fn new(start: usize, count: Option<usize>) -> Self {
        let levels = levels();
        let index = start.min(levels.len() - 1);
        let garden = Self::garden(&levels[index], count);
        Self {
            levels,
            index,
            garden,
            results: Vec::new(),
            attempt: 1,
            ended_for: None,
            won: false,
            failed: false,
            count,
        }
    }
}

/// The player's spirit: where it hovers, which way it last moved, and the order for
/// the next step (cleared when used).
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Spirit {
    /// Position x.
    pub x: f32,
    /// Position y.
    pub y: f32,
    /// Unit heading of the last move (a wind charm blows this way).
    pub dir: (f32, f32),
    /// Order for the next step.
    pub order: Order,
}

impl Default for Spirit {
    fn default() -> Self {
        Self {
            x: 150.0,
            y: 150.0,
            dir: (1.0, 0.0),
            order: Order::None,
        }
    }
}

/// Marker: the scripted spirit plays.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct KodamaAutoplay;

/// Rules of Kodama.
#[derive(Debug, Clone, Copy)]
pub struct KodamaLogicPlugin {
    /// Let the scripted spirit play.
    pub autoplay: bool,
    /// Valley to start on (0 to 15).
    pub start: usize,
    /// Sim steps per 60th of a second (1 in play).
    pub speed: u32,
    /// Creatures per valley (`None`: full size).
    pub count: Option<usize>,
}

impl Default for KodamaLogicPlugin {
    fn default() -> Self {
        Self {
            autoplay: false,
            start: 0,
            speed: 1,
            count: None,
        }
    }
}

impl Plugin for KodamaLogicPlugin {
    fn build(&self, app: &mut App) {
        let valley = Valley::new(self.start, self.count);
        let spirit = Spirit {
            x: valley.garden.level.start.0,
            y: valley.garden.level.start.1,
            ..Spirit::default()
        };
        let campaign = campaign(&valley, self.autoplay);
        app.insert_resource(Time::<Fixed>::from_hz(60.0 * f64::from(self.speed.max(1))))
            .insert_resource(valley)
            .insert_resource(campaign)
            .init_resource::<Jump>()
            .insert_resource(spirit)
            .add_systems(FixedUpdate, step_valley)
            .add_systems(
                Update,
                (next_valley, follow_campaign)
                    .chain()
                    .after(crate::Controls),
            );
        if self.autoplay {
            app.insert_resource(KodamaAutoplay);
        }
    }
}

fn step_valley(
    mut valley: ResMut<Valley>,
    mut spirit: ResMut<Spirit>,
    auto: Option<Res<KodamaAutoplay>>,
) {
    if valley.ended_for.is_some() || valley.won || valley.failed {
        if !valley.failed {
            valley.garden.idle();
        }
        return;
    }
    let order = if auto.is_some() {
        autopilot(&valley.garden)
    } else {
        std::mem::take(&mut spirit.order)
    };
    valley.garden.step(order);
    let s = valley.garden.stats();
    if s.won {
        valley.ended_for = Some(0.0);
        let tick = s.tick;
        valley.results.push(tick);
        let l = &valley.garden.level;
        println!(
            "GameCraft: valley {} {} ({}, {}) awake in {:.1} s, {} of {} {} left",
            valley.index + 1,
            l.name,
            l.season.name(),
            l.season.creature(),
            tick as f32 / 60.0,
            s.alive,
            valley.garden.species.count,
            l.season.creature()
        );
    } else if s.lost {
        valley.ended_for = Some(0.0);
        let l = &valley.garden.level;
        if auto.is_some() {
            println!(
                "{LOSS_MARKER} valley {} {} ({} of {} shrines awake, tick {})",
                valley.index + 1,
                l.name,
                s.awake,
                s.shrines,
                s.tick
            );
            valley.failed = true;
        } else {
            println!(
                "GameCraft: night fell on {}; the valley begins again",
                l.name
            );
        }
    }
}

/// After a valley ends: a pause, then the next one (or the same one again after a
/// lost attempt), or the win.
fn next_valley(time: Res<Time>, mut valley: ResMut<Valley>, mut spirit: ResMut<Spirit>) {
    let Some(t) = valley.ended_for else { return };
    if valley.won || valley.failed {
        return;
    }
    let t = t + time.delta_secs();
    valley.ended_for = Some(t);
    if t < VALLEY_PAUSE {
        return;
    }
    let won_this = valley.garden.stats().won;
    if won_this && valley.index + 1 >= valley.levels.len() {
        valley.won = true;
        let total: u32 = valley.results.iter().sum();
        println!(
            "{WIN_MARKER}: {} valleys, {} shrines, {:.0} s in all",
            valley.levels.len(),
            valley.levels.iter().map(|l| l.shrines.len()).sum::<usize>(),
            total as f32 / 60.0
        );
        return;
    }
    if won_this {
        valley.index += 1;
        valley.attempt = 1;
    } else {
        valley.attempt += 1;
    }
    let level = valley.levels[valley.index].clone();
    valley.garden = Valley::garden(&level, valley.count);
    valley.ended_for = None;
    *spirit = Spirit {
        x: level.start.0,
        y: level.start.1,
        ..Spirit::default()
    };
}

/// The map's view: sixteen valleys, four to a season. Autoplay and tests keep
/// progress in memory only.
fn campaign(valley: &Valley, autoplay: bool) -> Campaign {
    let levels = valley
        .levels
        .iter()
        .map(|l| LevelInfo {
            name: l.name.to_string(),
            chapter: format!("{:?}", l.season),
        })
        .collect();
    let dir = if autoplay || cfg!(test) {
        None
    } else {
        progress_dir()
    };
    Campaign::new("kodama", "Kodama", "s", levels).saved_in(dir)
}

/// Keep the map in step: record each valley woken (seconds), load a valley
/// picked on the map, and follow the valley in hand.
#[allow(clippy::needless_pass_by_value)]
fn follow_campaign(
    mut valley: ResMut<Valley>,
    mut spirit: ResMut<Spirit>,
    mut campaign: ResMut<Campaign>,
    mut jump: ResMut<Jump>,
    mut watch: Local<ResultWatch>,
) {
    if watch.grew(valley.results.len()) {
        if let Some(&tick) = valley.results.last() {
            let index = valley.index;
            campaign.record(index, tick.div_ceil(60), None);
        }
    }
    if let Some(i) = jump.0.take() {
        if i < valley.levels.len() {
            let level = valley.levels[i].clone();
            valley.index = i;
            valley.attempt = 1;
            valley.won = false;
            valley.failed = false;
            valley.garden = Valley::garden(&level, valley.count);
            valley.ended_for = None;
            *spirit = Spirit {
                x: level.start.0,
                y: level.start.1,
                ..Spirit::default()
            };
        }
    }
    if campaign.current != valley.index {
        campaign.current = valley.index;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamecraft_sim::kodama::{Charm, CharmKind};
    use std::time::Duration;

    fn headless(plugin: KodamaLogicPlugin) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f64(1.0 / 60.0),
            ))
            .add_plugins(plugin);
        app
    }

    #[test]
    fn a_queued_order_is_used_once() {
        let mut app = headless(KodamaLogicPlugin {
            count: Some(200),
            ..KodamaLogicPlugin::default()
        });
        app.update();
        let (x, y) = app.world().resource::<Valley>().garden.level.start;
        app.world_mut().resource_mut::<Spirit>().order = Order::Place(Charm {
            kind: CharmKind::Lantern,
            x,
            y,
            dir: (1.0, 0.0),
        });
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(app.world().resource::<Valley>().garden.charms.len(), 1);
        assert_eq!(app.world().resource::<Spirit>().order, Order::None);
    }

    #[test]
    fn autoplay_wakes_the_first_valley_and_moves_on() {
        let mut app = headless(KodamaLogicPlugin {
            autoplay: true,
            count: Some(600),
            speed: 1,
            start: 0,
        });
        for _ in 0..30_000 {
            app.update();
            if app.world().resource::<Valley>().index > 0 || app.world().resource::<Valley>().failed
            {
                break;
            }
        }
        let v = app.world().resource::<Valley>();
        assert!(!v.failed, "autoplay lost the first valley");
        assert_eq!(v.index, 1);
        assert_eq!(v.results.len(), 1);
    }
}
