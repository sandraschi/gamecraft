//! Level select and saved progress for the multi-level Bevy games (Uhrwerk,
//! Kodama, Nachtzug). Each game lists its levels with chapter and par; when a
//! human clears a level the best score is kept in
//! `<data dir>/GameCraft/progress/<game>.json` (APPDATA on Windows,
//! `XDG_DATA_HOME` or `~/.local/share` elsewhere, or `GAMECRAFT_PROGRESS_DIR`).
//! A level is open once the one before it is cleared. The map overlay that
//! lets the player pick a level lives in `map.rs` (feature `render`); the game
//! answers a [`Jump`] by loading that level.
//!
//! Autoplay never records: the gates must not unlock anything for a person.

use std::collections::BTreeMap;
use std::path::PathBuf;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// One level as the map shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelInfo {
    /// Its name ("Mossy Ford", "Floor 7").
    pub name: String,
    /// Chapter, wing or season it belongs to; the map gives each its own row.
    pub chapter: String,
}

/// A cleared level's best result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Best {
    /// Score: ticks, loops or seconds; lower is better.
    pub score: u32,
    /// The par it was measured against, when the game has one.
    pub par: Option<u32>,
}

/// What is saved per game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Saved {
    /// Level index (0-based) to its best result.
    best: BTreeMap<usize, Best>,
}

/// A game's levels and the player's progress through them.
#[derive(Resource, Debug, Clone)]
pub struct Campaign {
    /// File stem, e.g. `uhrwerk`.
    pub game: &'static str,
    /// Shown on the map.
    pub title: &'static str,
    /// What a score counts: "ticks", "loops", "s".
    pub unit: &'static str,
    /// Every level in play order.
    pub levels: Vec<LevelInfo>,
    /// Cleared levels and their best results.
    pub best: BTreeMap<usize, Best>,
    /// Level being played now (the game keeps this up to date).
    pub current: usize,
    /// Where progress is saved (`None`: kept in memory only, as in autoplay and tests).
    pub file: Option<PathBuf>,
}

/// The level the player picked on the map; the game loads it and clears this.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Jump(pub Option<usize>);

/// Folder that holds the progress files.
#[must_use]
pub fn progress_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("GAMECRAFT_PROGRESS_DIR") {
        return Some(PathBuf::from(dir));
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
            })
    };
    base.map(|b| b.join("GameCraft").join("progress"))
}

impl Campaign {
    /// A campaign with nothing cleared and nothing saved.
    #[must_use]
    pub fn new(
        game: &'static str,
        title: &'static str,
        unit: &'static str,
        levels: Vec<LevelInfo>,
    ) -> Self {
        Self {
            game,
            title,
            unit,
            levels,
            best: BTreeMap::new(),
            current: 0,
            file: None,
        }
    }

    /// Read and keep saving to `<dir>/<game>.json`; a missing or broken file is a fresh start.
    #[must_use]
    pub fn saved_in(mut self, dir: Option<PathBuf>) -> Self {
        let Some(dir) = dir else { return self };
        let file = dir.join(format!("{}.json", self.game));
        if let Ok(text) = std::fs::read_to_string(&file) {
            if let Ok(saved) = serde_json::from_str::<Saved>(text.as_str()) {
                self.best = saved
                    .best
                    .into_iter()
                    .filter(|(i, _)| *i < self.levels.len())
                    .collect();
            }
        }
        self.file = Some(file);
        self
    }

    /// May the player start this level from the map?
    #[must_use]
    pub fn open(&self, index: usize) -> bool {
        index < self.levels.len()
            && (index == 0
                || self.best.contains_key(&index)
                || self.best.contains_key(&(index - 1)))
    }

    /// Cleared levels.
    #[must_use]
    pub fn cleared(&self) -> usize {
        self.best.len()
    }

    /// Note a cleared level; returns true when it is a new best (and saves it).
    pub fn record(&mut self, index: usize, score: u32, par: Option<u32>) -> bool {
        if index >= self.levels.len() {
            return false;
        }
        let better = self.best.get(&index).is_none_or(|b| score < b.score);
        if better {
            self.best.insert(index, Best { score, par });
            self.save();
        }
        better
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let saved = Saved {
            best: self.best.clone(),
        };
        let Ok(text) = serde_json::to_string_pretty(&saved) else {
            return;
        };
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(err) = std::fs::write(file, text) {
            eprintln!(
                "GameCraft: could not save progress to {}: {err}",
                file.display()
            );
        }
    }

    /// Chapters in play order, each with the indices of its levels.
    #[must_use]
    pub fn chapters(&self) -> Vec<(String, Vec<usize>)> {
        let mut out: Vec<(String, Vec<usize>)> = Vec::new();
        for (i, level) in self.levels.iter().enumerate() {
            match out.last_mut() {
                Some((name, list)) if *name == level.chapter => list.push(i),
                _ => out.push((level.chapter.clone(), vec![i])),
            }
        }
        out
    }

    /// One line about a level for the map: name, best, par.
    #[must_use]
    pub fn describe(&self, index: usize) -> String {
        let Some(level) = self.levels.get(index) else {
            return String::new();
        };
        let head = format!("{} {}: {}", level.chapter, index + 1, level.name);
        match self.best.get(&index) {
            Some(b) => match b.par {
                Some(par) if b.score <= par => format!(
                    "{head}  -  best {} {} (par {par}, at par)",
                    b.score, self.unit
                ),
                Some(par) => format!("{head}  -  best {} {} (par {par})", b.score, self.unit),
                None => format!("{head}  -  best {} {}", b.score, self.unit),
            },
            None if self.open(index) => format!("{head}  -  open"),
            None => format!("{head}  -  locked (clear the level before it)"),
        }
    }
}

/// Watches a game's list of results and records each new one for the level in
/// hand: games push a result when a level is won, so a longer list is a win.
#[derive(Debug, Default)]
pub struct ResultWatch(usize);

impl ResultWatch {
    /// True once per newly pushed result.
    pub fn grew(&mut self, len: usize) -> bool {
        let grew = len > self.0;
        self.0 = len;
        grew
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels() -> Vec<LevelInfo> {
        ["A", "A", "B", "B", "B"]
            .iter()
            .enumerate()
            .map(|(i, c)| LevelInfo {
                name: format!("L{i}"),
                chapter: (*c).to_string(),
            })
            .collect()
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gamecraft-campaign-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn levels_open_one_after_another() {
        let mut c = Campaign::new("t", "T", "ticks", levels());
        assert!(c.open(0));
        assert!(!c.open(1));
        assert!(c.record(0, 9, Some(8)));
        assert!(c.open(1));
        assert!(!c.open(2));
        assert!(!c.open(5), "past the end");
    }

    #[test]
    fn only_a_better_score_replaces_the_best() {
        let mut c = Campaign::new("t", "T", "ticks", levels());
        assert!(c.record(2, 12, Some(10)));
        assert!(!c.record(2, 14, Some(10)));
        assert!(c.record(2, 10, Some(10)));
        assert_eq!(c.best[&2].score, 10);
        assert!(c.describe(2).contains("at par"));
    }

    #[test]
    fn progress_survives_a_restart() {
        let dir = scratch("save");
        let mut c = Campaign::new("t", "T", "loops", levels()).saved_in(Some(dir.clone()));
        c.record(0, 3, Some(2));
        c.record(1, 4, None);
        let again = Campaign::new("t", "T", "loops", levels()).saved_in(Some(dir.clone()));
        assert_eq!(again.best, c.best);
        assert!(again.open(2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_file_is_a_fresh_start() {
        let dir = scratch("broken");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("t.json"), "not json");
        let c = Campaign::new("t", "T", "s", levels()).saved_in(Some(dir.clone()));
        assert_eq!(c.cleared(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn chapters_group_levels_in_order() {
        let c = Campaign::new("t", "T", "s", levels());
        assert_eq!(
            c.chapters(),
            vec![
                ("A".to_string(), vec![0, 1]),
                ("B".to_string(), vec![2, 3, 4])
            ]
        );
    }

    #[test]
    fn the_watch_fires_once_per_new_result() {
        let mut w = ResultWatch::default();
        assert!(!w.grew(0));
        assert!(w.grew(1));
        assert!(!w.grew(1));
        assert!(w.grew(2));
    }
}
