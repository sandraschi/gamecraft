//! The game board: every game and idea in five columns, one lane per runtime.
//!
//! Backlog (ideas and parked games), Building (never gated), Testing (gate
//! failing), Verified (gate passing), Approved (played by hand and signed off).
//! A game's column comes from its last gate result unless it was placed by hand,
//! and the rules keep a placement honest: nothing reaches Verified or Approved
//! without a passing gate, and a game placed there drops back to its gate column
//! as soon as the gate fails. Ideas are games not made yet; they stay in Backlog
//! or Building until one is made.
//!
//! The desktop board, `gamecraft-cli board` and the `board.*` registry commands
//! (so MCP too) all use this module and `board.json` at the repo root.

use crate::catalog::{GameEntry, GameKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Ideas and parked games.
pub const BACKLOG: &str = "backlog";
/// Made, never gated.
pub const BUILDING: &str = "building";
/// Gate failing.
pub const TESTING: &str = "testing";
/// Gate passing.
pub const VERIFIED: &str = "verified";
/// Gate passing and signed off by hand.
pub const APPROVED: &str = "approved";
/// Every column, left to right.
pub const COLUMNS: [&str; 5] = [BACKLOG, BUILDING, TESTING, VERIFIED, APPROVED];

/// Prefix of idea card ids (`idea:3`).
pub const IDEA: &str = "idea:";
/// File name of the board, at the repo root.
pub const BOARD_FILE: &str = "board.json";

/// A game that does not exist yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Idea {
    /// Stable number, unique within the board.
    pub id: u32,
    /// What the game is; also the prompt when it is made.
    pub title: String,
    /// Runtime lane (`godot`, `web`, `bevy`).
    pub lane: String,
    /// [`BACKLOG`] or [`BUILDING`].
    pub column: String,
}

/// What `board.json` holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardFile {
    /// Game card id (`runtime/slug`; older files: bare slug) to its hand-placed column.
    #[serde(default)]
    pub placed: BTreeMap<String, String>,
    /// Ideas, in card order.
    #[serde(default)]
    pub ideas: Vec<Idea>,
}

/// Card id of a game: runtime and slug. Slugs repeat across runtimes (Godot
/// and Bevy both have `maze`).
#[must_use]
pub fn game_id(game: &GameEntry) -> String {
    format!("{}/{}", game.kind.as_str(), game.slug)
}

/// Card id of an idea.
#[must_use]
pub fn idea_card(id: u32) -> String {
    format!("{IDEA}{id}")
}

/// Idea number of a card id, if it is an idea.
#[must_use]
pub fn idea_id(card: &str) -> Option<u32> {
    card.strip_prefix(IDEA).and_then(|n| n.parse().ok())
}

/// The column a game's gate result puts it in.
#[must_use]
pub fn gate_column(game: &GameEntry) -> &'static str {
    match &game.verify {
        None => BUILDING,
        Some(v) if v.pass => VERIFIED,
        Some(_) => TESTING,
    }
}

/// Does the game's last gate pass?
#[must_use]
pub fn passes(game: &GameEntry) -> bool {
    game.verify.as_ref().is_some_and(|v| v.pass)
}

/// The workflow rule. `idea`: the card has no game yet; `pass`: its gate passes.
///
/// # Errors
/// Why the move is refused.
pub fn allow(idea: bool, pass: bool, to: &str) -> Result<(), String> {
    if !COLUMNS.contains(&to) {
        return Err(format!(
            "There is no column '{to}'; use one of {}.",
            COLUMNS.join(", ")
        ));
    }
    if idea {
        return match to {
            BACKLOG | BUILDING => Ok(()),
            _ => Err("An idea has no game yet. Make it first (Help > Making a new game).".into()),
        };
    }
    match to {
        VERIFIED | APPROVED if !pass => {
            Err("Only a game with a passing gate goes here. Run tests first.".into())
        }
        _ => Ok(()),
    }
}

/// The column a game shows in: its hand placement while the rules still allow
/// it, otherwise its gate column.
#[must_use]
pub fn column_for(game: &GameEntry, file: &BoardFile) -> String {
    file.placed
        .get(game_id(game).as_str())
        .or_else(|| file.placed.get(game.slug.as_str()))
        .filter(|col| allow(false, passes(game), col.as_str()).is_ok())
        .cloned()
        .unwrap_or_else(|| gate_column(game).to_string())
}

/// Where `board.json` lives under a repo root.
#[must_use]
pub fn path(root: &Path) -> PathBuf {
    root.join(BOARD_FILE)
}

/// Read the board; a missing or unreadable file is an empty board.
#[must_use]
pub fn load(root: &Path) -> BoardFile {
    std::fs::read_to_string(path(root))
        .ok()
        .and_then(|text| serde_json::from_str(text.as_str()).ok())
        .unwrap_or_default()
}

/// Write the board.
///
/// # Errors
/// When the file cannot be written.
pub fn save(root: &Path, file: &BoardFile) -> Result<(), String> {
    let target = path(root);
    let mut text = serde_json::to_string_pretty(file).map_err(|e| e.to_string())?;
    text.push('\n');
    std::fs::write(&target, text).map_err(|e| format!("cannot write {}: {e}", target.display()))
}

/// Next free idea number.
#[must_use]
pub fn next_idea_id(file: &BoardFile) -> u32 {
    file.ideas
        .iter()
        .map(|i| i.id)
        .max()
        .map_or(1, |m| m.saturating_add(1))
}

/// Add an idea and return its number. A column other than Backlog or Building
/// becomes Backlog; an unknown lane becomes `godot`.
pub fn add_idea(file: &mut BoardFile, title: &str, lane: &str, column: &str) -> u32 {
    let id = next_idea_id(file);
    let lane = if GameKind::ALL.iter().any(|k| k.as_str() == lane) {
        lane.to_string()
    } else {
        GameKind::Godot.as_str().to_string()
    };
    let column = if allow(true, false, column).is_ok() {
        column.to_string()
    } else {
        BACKLOG.to_string()
    };
    file.ideas.push(Idea {
        id,
        title: title.trim().to_string(),
        lane,
        column,
    });
    id
}

/// Remove an idea. Returns whether it existed.
pub fn remove_idea(file: &mut BoardFile, id: u32) -> bool {
    let before = file.ideas.len();
    file.ideas.retain(|i| i.id != id);
    file.ideas.len() != before
}

/// Find the game a card reference names: a card id (`godot/maze`) or a bare
/// slug when only one runtime has it.
///
/// # Errors
/// When nothing matches, or a bare slug is ambiguous (the message lists the ids).
pub fn resolve_game<'a>(games: &'a [GameEntry], card: &str) -> Result<&'a GameEntry, String> {
    if let Some(game) = games.iter().find(|g| game_id(g) == card) {
        return Ok(game);
    }
    let same: Vec<&GameEntry> = games.iter().filter(|g| g.slug == card).collect();
    match same.as_slice() {
        [one] => Ok(one),
        [] => Err(format!("There is no game or idea '{card}'.")),
        many => Err(format!(
            "'{card}' is ambiguous; use one of {}.",
            many.iter()
                .map(|g| game_id(g))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Move a card (game id, bare slug or `idea:N`) to a column, and for an idea
/// optionally to another lane. Returns a one-line summary.
///
/// # Errors
/// Unknown card, unknown column, or a move the rules refuse.
pub fn move_card(
    games: &[GameEntry],
    file: &mut BoardFile,
    card: &str,
    to: &str,
    lane: Option<&str>,
) -> Result<String, String> {
    if let Some(id) = idea_id(card) {
        allow(true, false, to)?;
        let idea = file
            .ideas
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or_else(|| format!("There is no idea {id}."))?;
        idea.column = to.to_string();
        if let Some(lane) = lane.filter(|l| GameKind::ALL.iter().any(|k| k.as_str() == *l)) {
            idea.lane = lane.to_string();
        }
        return Ok(format!("Idea '{}' is in {to}.", idea.title));
    }
    let game = resolve_game(games, card)?;
    allow(false, passes(game), to)?;
    let key = game_id(game);
    // A placement saved before ids carried the runtime is keyed by slug.
    file.placed.remove(game.slug.as_str());
    if to == gate_column(game) {
        file.placed.remove(key.as_str());
    } else {
        file.placed.insert(key, to.to_string());
    }
    Ok(format!("{} is in {to}.", game.title))
}

/// The whole board as JSON: columns in order, each with its cards.
#[must_use]
pub fn snapshot(games: &[GameEntry], file: &BoardFile) -> Value {
    let mut columns: Vec<Value> = Vec::new();
    for column in COLUMNS {
        let mut cards: Vec<Value> = Vec::new();
        for game in games.iter().filter(|g| column_for(g, file) == column) {
            cards.push(json!({
                "id": game_id(game),
                "kind": "game",
                "title": game.title,
                "lane": game.kind.as_str(),
                "group": game.group,
                "gate": game.verify.as_ref().map(|v| if v.pass { "passed" } else { "failed" }),
                "placed_by_hand": column != gate_column(game),
            }));
        }
        for idea in file.ideas.iter().filter(|i| i.column == column) {
            cards.push(json!({
                "id": idea_card(idea.id),
                "kind": "idea",
                "title": idea.title,
                "lane": idea.lane,
            }));
        }
        columns.push(json!({"id": column, "count": cards.len(), "cards": cards}));
    }
    json!({"columns": columns})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::VerifySummary;

    fn game(kind: GameKind, slug: &str, verify: Option<bool>) -> GameEntry {
        GameEntry {
            kind,
            slug: slug.to_string(),
            title: slug.to_uppercase(),
            group: "Puzzles".to_string(),
            description: String::new(),
            dir: PathBuf::from(slug),
            verify: verify.map(|pass| VerifySummary {
                pass,
                failed: (!pass).then(|| "stuck".to_string()),
                progress: "won".to_string(),
                when: String::new(),
                self_test: None,
            }),
        }
    }

    #[test]
    fn gate_decides_the_default_column() {
        let file = BoardFile::default();
        assert_eq!(
            column_for(&game(GameKind::Godot, "a", None), &file),
            BUILDING
        );
        assert_eq!(
            column_for(&game(GameKind::Godot, "b", Some(false)), &file),
            TESTING
        );
        assert_eq!(
            column_for(&game(GameKind::Godot, "c", Some(true)), &file),
            VERIFIED
        );
    }

    #[test]
    fn rules_guard_verified_approved_and_unknown_columns() {
        assert!(allow(false, false, APPROVED).is_err());
        assert!(allow(false, false, VERIFIED).is_err());
        assert!(allow(false, true, APPROVED).is_ok());
        assert!(allow(false, false, BACKLOG).is_ok());
        assert!(allow(true, true, TESTING).is_err());
        assert!(allow(true, false, BUILDING).is_ok());
        assert!(allow(false, true, "done").is_err());
    }

    #[test]
    fn approval_drops_back_when_the_gate_fails() {
        let mut file = BoardFile::default();
        file.placed.insert("godot/c".into(), APPROVED.into());
        assert_eq!(
            column_for(&game(GameKind::Godot, "c", Some(true)), &file),
            APPROVED
        );
        assert_eq!(
            column_for(&game(GameKind::Godot, "c", Some(false)), &file),
            TESTING
        );
    }

    #[test]
    fn legacy_slug_placements_still_count_and_are_rekeyed_on_move() {
        let games = vec![game(GameKind::Godot, "c", Some(true))];
        let mut file = BoardFile::default();
        file.placed.insert("c".into(), APPROVED.into());
        assert_eq!(column_for(&games[0], &file), APPROVED);
        assert!(move_card(&games, &mut file, "c", BACKLOG, None).is_ok());
        assert_eq!(
            file.placed.get("godot/c").map(String::as_str),
            Some(BACKLOG)
        );
        assert!(!file.placed.contains_key("c"));
    }

    #[test]
    fn moving_to_the_gate_column_clears_the_placement() {
        let games = vec![game(GameKind::Godot, "c", Some(true))];
        let mut file = BoardFile::default();
        assert!(move_card(&games, &mut file, "godot/c", APPROVED, None).is_ok());
        assert!(move_card(&games, &mut file, "godot/c", VERIFIED, None).is_ok());
        assert!(file.placed.is_empty());
    }

    #[test]
    fn refused_moves_change_nothing() {
        let games = vec![game(GameKind::Godot, "a", None)];
        let mut file = BoardFile::default();
        assert!(move_card(&games, &mut file, "godot/a", APPROVED, None).is_err());
        assert_eq!(file, BoardFile::default());
    }

    #[test]
    fn bare_slug_is_resolved_or_reported_ambiguous() {
        let games = vec![
            game(GameKind::Godot, "maze", None),
            game(GameKind::Bevy, "maze", Some(true)),
            game(GameKind::Web, "hoshi", Some(true)),
        ];
        assert!(resolve_game(&games, "hoshi").is_ok());
        assert!(resolve_game(&games, "bevy/maze").is_ok());
        let err = resolve_game(&games, "maze").err().unwrap_or_default();
        assert!(
            err.contains("godot/maze") && err.contains("bevy/maze"),
            "{err}"
        );
        assert!(resolve_game(&games, "nope").is_err());
    }

    #[test]
    fn ideas_are_added_moved_and_removed() {
        let mut file = BoardFile::default();
        let id = add_idea(&mut file, " Lighthouse keeper ", "web", VERIFIED);
        assert_eq!(
            file.ideas.first(),
            Some(&Idea {
                id,
                title: "Lighthouse keeper".into(),
                lane: "web".into(),
                column: BACKLOG.into(),
            })
        );
        assert!(move_card(&[], &mut file, &idea_card(id), BUILDING, Some("bevy")).is_ok());
        assert!(move_card(&[], &mut file, &idea_card(id), TESTING, None).is_err());
        assert_eq!(file.ideas.first().map(|i| i.lane.as_str()), Some("bevy"));
        assert_eq!(add_idea(&mut file, "x", "nope", BACKLOG), id + 1);
        assert_eq!(file.ideas.last().map(|i| i.lane.as_str()), Some("godot"));
        assert!(remove_idea(&mut file, id));
        assert!(!remove_idea(&mut file, id));
    }

    #[test]
    fn snapshot_lists_columns_in_order_with_cards() {
        let games = vec![
            game(GameKind::Godot, "a", None),
            game(GameKind::Web, "b", Some(true)),
        ];
        let mut file = BoardFile::default();
        add_idea(&mut file, "idea one", "godot", BACKLOG);
        let snap = snapshot(&games, &file);
        let ids: Vec<&str> = snap["columns"]
            .as_array()
            .map_or_default(|cols| cols.iter().filter_map(|c| c["id"].as_str()).collect());
        assert_eq!(ids, COLUMNS.to_vec());
        assert_eq!(snap["columns"][0]["cards"][0]["id"], "idea:1");
        assert_eq!(snap["columns"][1]["cards"][0]["id"], "godot/a");
        assert_eq!(snap["columns"][3]["cards"][0]["id"], "web/b");
    }

    #[test]
    fn board_file_round_trips_on_disk() {
        let dir = std::env::temp_dir().join(format!("gc-board-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut file = BoardFile::default();
        file.placed.insert("godot/pong".into(), APPROVED.into());
        add_idea(&mut file, "x", "bevy", BACKLOG);
        assert!(save(&dir, &file).is_ok());
        assert_eq!(load(&dir), file);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
