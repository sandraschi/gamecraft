//! Board mode (F4): the games as a kanban board, one swimlane per runtime.
//!
//! Columns follow how a game gets made here:
//! Backlog (ideas and parked games), Building (never gated), Testing (gate
//! failing), Verified (gate passing) and Approved (played by hand and signed off).
//! A game's column comes from its last gate result unless it was placed by hand,
//! and the workflow rules keep a hand placement honest: nothing reaches Verified
//! or Approved without a passing gate, and a game placed there drops back to its
//! gate column as soon as the gate fails. Ideas are cards without a game yet;
//! they live in Backlog or Building until one is made.
//!
//! Hand placements and ideas persist in `board.json` at the repo root, so agents
//! can read the plan too. The board widget is craft-biz's (`vendor::kanban`).

use crate::state::{DepotGame, DesktopState, GameKind};
use crate::vendor::biz_theme::Tone;
use crate::vendor::kanban::{self, Card, Column, Event, Lane};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Ideas and parked games.
pub(crate) const BACKLOG: &str = "backlog";
/// Made, never gated.
pub(crate) const BUILDING: &str = "building";
/// Gate failing.
pub(crate) const TESTING: &str = "testing";
/// Gate passing.
pub(crate) const VERIFIED: &str = "verified";
/// Gate passing and signed off by hand.
pub(crate) const APPROVED: &str = "approved";

/// Prefix of idea card ids (games use their slug).
const IDEA: &str = "idea:";
/// File name of the persisted board, at the repo root.
const BOARD_FILE: &str = "board.json";
/// Undo depth.
const UNDO_CAP: usize = 32;

/// A game that does not exist yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Idea {
    /// Stable number, unique within the board.
    pub(crate) id: u32,
    /// What the game is.
    pub(crate) title: String,
    /// Runtime lane (`godot`, `web`, `bevy`).
    pub(crate) lane: String,
    /// [`BACKLOG`] or [`BUILDING`].
    pub(crate) column: String,
}

/// What `board.json` holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BoardFile {
    /// Game slug to the column it was placed in by hand.
    #[serde(default)]
    pub(crate) placed: BTreeMap<String, String>,
    /// Ideas, in card order.
    #[serde(default)]
    pub(crate) ideas: Vec<Idea>,
}

/// Board view state: the file, where it lives, undo, selection, idea editing.
#[derive(Debug, Default)]
pub(crate) struct BoardState {
    /// Current placements and ideas.
    pub(crate) file: BoardFile,
    /// Where it is saved (`None` in tests or outside the repo).
    pub(crate) path: Option<PathBuf>,
    /// Earlier versions for Ctrl+Z on the board.
    undo: Vec<BoardFile>,
    /// Selected card id.
    pub(crate) selected: Option<String>,
    /// Title being typed for a new idea.
    pub(crate) draft: String,
}

impl BoardState {
    /// Load `board.json` from the repo root, or start empty.
    #[must_use]
    pub(crate) fn load() -> Self {
        let path = gamecraft_mcp::catalog::find_root(None).map(|root| root.join(BOARD_FILE));
        let file = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| serde_json::from_str(text.as_str()).ok())
            .unwrap_or_default();
        Self {
            file,
            path,
            ..Self::default()
        }
    }

    /// Remember the current file for undo, then let `change` edit it.
    fn edit(&mut self, change: impl FnOnce(&mut BoardFile)) {
        let before = self.file.clone();
        change(&mut self.file);
        if self.file != before {
            self.undo.push(before);
            if self.undo.len() > UNDO_CAP {
                self.undo.remove(0);
            }
        }
    }

    /// Write `board.json`; returns an error line for the status bar.
    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut text = serde_json::to_string_pretty(&self.file).map_err(|e| e.to_string())?;
        text.push('\n');
        std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
    }

    /// Next free idea number.
    fn next_idea_id(&self) -> u32 {
        self.file
            .ideas
            .iter()
            .map(|i| i.id)
            .max()
            .map_or(1, |m| m.saturating_add(1))
    }
}

/// Card id of a game: runtime and slug. Slugs repeat across runtimes (Godot and
/// Bevy both have `maze`) and the board needs one widget id per card.
#[must_use]
pub(crate) fn game_id(game: &DepotGame) -> String {
    format!("{}/{}", game.kind.as_str(), game.slug)
}

/// The column a game's gate result puts it in.
#[must_use]
pub(crate) fn gate_column(game: &DepotGame) -> &'static str {
    match &game.verify {
        None => BUILDING,
        Some(v) if v.pass => VERIFIED,
        Some(_) => TESTING,
    }
}

/// Does the game's last gate pass?
fn passes(game: &DepotGame) -> bool {
    game.verify.as_ref().is_some_and(|v| v.pass)
}

/// The workflow rule. `idea`: the card has no game yet; `pass`: its gate passes.
///
/// # Errors
/// The reason the move is refused, shown on the board and in the status bar.
pub(crate) fn allow(idea: bool, pass: bool, to: &str) -> Result<(), String> {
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
        BACKLOG | BUILDING | TESTING | VERIFIED | APPROVED => Ok(()),
        _ => Err(format!("unknown column {to}")),
    }
}

/// The column a game shows in: its hand placement while the rules still allow
/// it, otherwise its gate column.
#[must_use]
pub(crate) fn column_for(game: &DepotGame, file: &BoardFile) -> String {
    file.placed
        .get(game_id(game).as_str())
        .or_else(|| file.placed.get(game.slug.as_str()))
        .filter(|col| allow(false, passes(game), col.as_str()).is_ok())
        .cloned()
        .unwrap_or_else(|| gate_column(game).to_string())
}

/// Board columns.
fn columns() -> [Column; 5] {
    [
        Column::new(BACKLOG, "Backlog", Tone::Neutral),
        Column::new(BUILDING, "Building", Tone::Info),
        Column::new(TESTING, "Testing", Tone::Danger),
        Column::new(VERIFIED, "Verified", Tone::Ok),
        Column::new(APPROVED, "Approved", Tone::Accent),
    ]
}

/// One lane per runtime.
fn lanes() -> Vec<Lane> {
    GameKind::ALL
        .iter()
        .map(|k| Lane {
            id: k.as_str().to_string(),
            title: k.label().to_string(),
        })
        .collect()
}

/// Card tone for a column.
fn tone(column: &str) -> Tone {
    match column {
        BUILDING => Tone::Info,
        TESTING => Tone::Danger,
        VERIFIED => Tone::Ok,
        APPROVED => Tone::Accent,
        _ => Tone::Neutral,
    }
}

/// Every card: games first (catalog order), then ideas.
#[must_use]
pub(crate) fn cards(games: &[DepotGame], file: &BoardFile, filter: &str) -> Vec<Card> {
    let needle = filter.trim().to_lowercase();
    let hit = |text: &str| needle.is_empty() || text.to_lowercase().contains(needle.as_str());
    let mut out = Vec::new();
    for game in games {
        if !(hit(game.title.as_str()) || hit(game.slug.as_str()) || hit(game.group.as_str())) {
            continue;
        }
        let column = column_for(game, file);
        let badge = match &game.verify {
            Some(v) if v.pass => Some(("gate passed".to_string(), Tone::Ok)),
            Some(_) => Some(("gate failed".to_string(), Tone::Danger)),
            None => None,
        };
        let mut meta = Vec::new();
        if let Some(v) = &game.verify {
            if !v.progress.is_empty() {
                meta.push(v.progress.clone());
            }
        }
        out.push(Card {
            id: game_id(game),
            lane: game.kind.as_str().to_string(),
            key: game.slug.clone(),
            title: game.title.clone(),
            tags: vec![(game.group.clone(), Tone::Neutral)],
            accent: tone(column.as_str()),
            badge,
            meta,
            blocked: game
                .verify
                .as_ref()
                .filter(|v| !v.pass)
                .map(|v| v.failed.clone().unwrap_or_else(|| "gate failed".into())),
            done: column == APPROVED,
            column,
            ..Card::default()
        });
    }
    for idea in &file.ideas {
        if !hit(idea.title.as_str()) {
            continue;
        }
        out.push(Card {
            id: format!("{IDEA}{}", idea.id),
            column: idea.column.clone(),
            lane: idea.lane.clone(),
            key: format!("IDEA-{}", idea.id),
            title: idea.title.clone(),
            tags: vec![("idea".to_string(), Tone::Violet)],
            accent: Tone::Violet,
            ..Card::default()
        });
    }
    out
}

/// Idea number of a card id, if it is an idea.
fn idea_id(card: &str) -> Option<u32> {
    card.strip_prefix(IDEA).and_then(|n| n.parse().ok())
}

/// Turn one board event into a change. Returns a status line, if any.
pub(crate) fn apply(board: &mut BoardState, games: &[DepotGame], event: &Event) -> Option<String> {
    match event {
        Event::Moved {
            card, to, to_lane, ..
        } => {
            if let Some(id) = idea_id(card) {
                let (to, lane) = (to.clone(), to_lane.clone());
                board.edit(|f| {
                    if let Some(idea) = f.ideas.iter_mut().find(|i| i.id == id) {
                        idea.column = to;
                        if !lane.is_empty() {
                            idea.lane = lane;
                        }
                    }
                });
                return Some(format!("idea moved to {to_lane} / {}", event_to(event)));
            }
            let game = games.iter().find(|g| game_id(g) == *card)?;
            // A game's lane is its runtime; only the column moves.
            let auto = gate_column(game);
            let (key, slug, to) = (card.clone(), game.slug.clone(), to.clone());
            board.edit(|f| {
                // A placement saved before ids carried the runtime is keyed by slug.
                f.placed.remove(slug.as_str());
                if to == auto {
                    f.placed.remove(key.as_str());
                } else {
                    f.placed.insert(key, to);
                }
            });
            Some(format!("{} moved to {}", game.title, event_to(event)))
        }
        Event::Refused { reason, .. } => Some(reason.clone()),
        Event::Select(id) => {
            board.selected = Some(id.clone());
            None
        }
        Event::Add { column, lane } => {
            let id = board.next_idea_id();
            let title = if board.draft.trim().is_empty() {
                format!("New idea {id}")
            } else {
                board.draft.trim().to_string()
            };
            let column = if allow(true, false, column).is_ok() {
                column.clone()
            } else {
                BACKLOG.to_string()
            };
            let lane = if lane.is_empty() {
                GameKind::Godot.as_str().to_string()
            } else {
                lane.clone()
            };
            board.edit(|f| {
                f.ideas.push(Idea {
                    id,
                    title,
                    lane,
                    column,
                });
            });
            board.draft.clear();
            board.selected = Some(format!("{IDEA}{id}"));
            Some("idea added".to_string())
        }
        Event::Undo => {
            let previous = board.undo.pop()?;
            board.file = previous;
            Some("board: undone".to_string())
        }
        Event::Open(_) => None,
    }
}

/// Target column of a move event, for status text.
fn event_to(event: &Event) -> &str {
    match event {
        Event::Moved { to, .. } => to.as_str(),
        _ => "",
    }
}

/// Header row: counts, the idea editor and the selected idea's controls.
fn header(state: &mut DesktopState, ui: &mut egui::Ui) {
    let total = state.depot_games.len();
    let approved = state
        .depot_games
        .iter()
        .filter(|g| column_for(g, &state.board.file) == APPROVED)
        .count();
    ui.horizontal_wrapped(|row| {
        row.heading("Board");
        row.label(format!(
            "{total} games, {approved} approved, {} ideas",
            state.board.file.ideas.len()
        ));
        row.separator();
        row.add(
            egui::TextEdit::singleline(&mut state.board.draft)
                .hint_text("new idea")
                .desired_width(200.0),
        );
        let add = row.button("Add idea").on_hover_text("Adds it to Backlog");
        let enter = row.input(|i| i.key_pressed(egui::Key::Enter)) && !state.board.draft.is_empty();
        if add.clicked() || enter {
            let event = Event::Add {
                column: BACKLOG.to_string(),
                lane: String::new(),
            };
            handle(state, &event);
        }
        if let Some(id) = state.board.selected.as_deref().and_then(idea_id) {
            row.separator();
            if let Some(idea) = state.board.file.ideas.iter().find(|i| i.id == id) {
                row.label(egui::RichText::new(idea.title.as_str()).strong());
            }
            if row.button("Delete idea").clicked() {
                state.board.edit(|f| f.ideas.retain(|i| i.id != id));
                state.board.selected = None;
                save(state);
            }
        }
    });
}

/// Save after a change and report a failure in the status bar.
fn save(state: &mut DesktopState) {
    if let Err(err) = state.board.save() {
        state.status = err;
    }
}

/// Apply one event to the shell: board edits, selection, opening a game.
fn handle(state: &mut DesktopState, event: &Event) {
    let changes = matches!(event, Event::Moved { .. } | Event::Add { .. } | Event::Undo);
    if let Some(line) = apply(&mut state.board, state.depot_games.as_slice(), event) {
        state.status = line;
    }
    match event {
        Event::Select(id) | Event::Open(id) => {
            if let Some(index) = state.depot_games.iter().position(|g| game_id(g) == *id) {
                if state.selected_game != Some(index) {
                    state.load_depot(index);
                }
                if matches!(event, Event::Open(_)) {
                    state.board_mode = false;
                    state.library = true;
                    state.scroll_to_selected = true;
                }
            }
        }
        _ => {}
    }
    if changes {
        save(state);
    }
}

/// Central panel in board mode.
pub(crate) fn show(state: &mut DesktopState, ui: &mut egui::Ui) {
    header(state, ui);
    ui.add_space(6.0);
    let columns = columns();
    let lanes = lanes();
    let cards = cards(
        state.depot_games.as_slice(),
        &state.board.file,
        state.depot_filter.as_str(),
    );
    let games = state.depot_games.clone();
    let rule = move |card: &Card, to: &str| {
        let idea = idea_id(card.id.as_str()).is_some();
        let pass = games.iter().any(|g| game_id(g) == card.id && passes(g));
        allow(idea, pass, to)
    };
    let selected = state.board.selected.clone();
    let events = egui::ScrollArea::both()
        .id_salt("board_scroll")
        .auto_shrink([false, false])
        .show(ui, |scroll| {
            kanban::Board::new("gamecraft_board", &columns, &cards)
                .lanes(&lanes)
                .rule(&rule)
                .selected(selected.as_deref())
                .column_width(236.0)
                .show(scroll)
        })
        .inner;
    for event in &events {
        handle(state, event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use gamecraft_mcp::catalog::VerifySummary;

    fn game(slug: &str, verify: Option<bool>) -> DepotGame {
        DepotGame {
            kind: GameKind::Godot,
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

    fn moved(card: &str, to: &str) -> Event {
        Event::Moved {
            card: card.to_string(),
            from: String::new(),
            to: to.to_string(),
            from_lane: "godot".to_string(),
            to_lane: "godot".to_string(),
            index: 0,
        }
    }

    #[test]
    fn gate_decides_the_default_column() {
        let file = BoardFile::default();
        assert_eq!(column_for(&game("a", None), &file), BUILDING);
        assert_eq!(column_for(&game("b", Some(false)), &file), TESTING);
        assert_eq!(column_for(&game("c", Some(true)), &file), VERIFIED);
    }

    #[test]
    fn rules_guard_verified_and_approved() {
        assert!(allow(false, false, APPROVED).is_err());
        assert!(allow(false, false, VERIFIED).is_err());
        assert!(allow(false, true, APPROVED).is_ok());
        assert!(allow(false, false, BACKLOG).is_ok());
        assert!(allow(true, true, TESTING).is_err());
        assert!(allow(true, false, BUILDING).is_ok());
    }

    #[test]
    fn approval_drops_back_when_the_gate_fails() {
        let mut file = BoardFile::default();
        file.placed.insert("c".into(), APPROVED.into());
        assert_eq!(column_for(&game("c", Some(true)), &file), APPROVED);
        assert_eq!(column_for(&game("c", Some(false)), &file), TESTING);
    }

    #[test]
    fn moving_back_to_the_gate_column_clears_the_placement() {
        let games = vec![game("c", Some(true))];
        let mut board = BoardState::default();
        apply(&mut board, &games, &moved("godot/c", APPROVED));
        assert_eq!(
            board.file.placed.get("godot/c").map(String::as_str),
            Some(APPROVED)
        );
        apply(&mut board, &games, &moved("godot/c", VERIFIED));
        assert!(board.file.placed.is_empty());
        apply(&mut board, &games, &Event::Undo);
        assert_eq!(
            board.file.placed.get("godot/c").map(String::as_str),
            Some(APPROVED)
        );
    }

    #[test]
    fn ideas_are_added_moved_and_carded() {
        let mut board = BoardState {
            draft: "Lighthouse keeper".into(),
            ..BoardState::default()
        };
        let add = Event::Add {
            column: VERIFIED.into(),
            lane: "web".into(),
        };
        apply(&mut board, &[], &add);
        let idea = board.file.ideas.first().cloned();
        assert_eq!(
            idea,
            Some(Idea {
                id: 1,
                title: "Lighthouse keeper".into(),
                lane: "web".into(),
                column: BACKLOG.into(),
            })
        );
        apply(&mut board, &[], &moved("idea:1", BUILDING));
        let cards = cards(&[], &board.file, "");
        assert_eq!(cards.len(), 1);
        assert_eq!(cards.first().map(|c| c.column.as_str()), Some(BUILDING));
        assert_eq!(cards.first().map(|c| c.lane.as_str()), Some("godot"));
    }

    #[test]
    fn filter_narrows_cards() {
        let games = vec![game("pong", Some(true)), game("maze", None)];
        let cards = cards(&games, &BoardFile::default(), "pon");
        assert_eq!(cards.len(), 1);
        assert!(cards.iter().all(|c| c.id == "godot/pong"));
    }

    #[test]
    fn board_file_round_trips() {
        let mut file = BoardFile::default();
        file.placed.insert("pong".into(), APPROVED.into());
        file.ideas.push(Idea {
            id: 3,
            title: "x".into(),
            lane: "bevy".into(),
            column: BACKLOG.into(),
        });
        let text = serde_json::to_string(&file).unwrap_or_default();
        let back: BoardFile = serde_json::from_str(text.as_str()).unwrap_or_default();
        assert_eq!(back, file);
    }

    #[test]
    fn board_renders_every_lane() {
        let mut state = DesktopState::from_text(
            "[gd_scene format=3]\n\n[node name=\"Root\" type=\"Node3D\"]\n",
            "uid://board",
        );
        // Bevy has a `maze` too: two cards with one slug must not share a widget id
        // (egui paints an id-clash warning, which the test harness turns into a panic).
        let bevy_maze = DepotGame {
            kind: GameKind::Bevy,
            ..game("maze", Some(true))
        };
        state.depot_games = vec![game("pong", Some(true)), game("maze", None), bevy_maze];
        state.board = BoardState::default();
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1400.0, 800.0))
            .build_ui_state(
                |ui, state: &mut DesktopState| {
                    crate::skin::apply(ui.ctx(), &state.skin);
                    show(state, ui);
                },
                state,
            );
        harness.run();
        assert!(harness.query_by_label("Board").is_some());
        for kind in GameKind::ALL {
            assert!(
                kanban::cell_rect(&harness.ctx, "gamecraft_board", BACKLOG, kind.as_str())
                    .is_some(),
                "no {} lane",
                kind.as_str()
            );
        }
        let pong = kanban::card_rect(&harness.ctx, "gamecraft_board", "godot/pong");
        let verified = kanban::cell_rect(&harness.ctx, "gamecraft_board", VERIFIED, "godot");
        assert!(
            pong.zip(verified).is_some_and(|(c, v)| v.contains_rect(c)),
            "pong should sit in Verified"
        );
        let maze = kanban::card_rect(&harness.ctx, "gamecraft_board", "godot/maze");
        let building = kanban::cell_rect(&harness.ctx, "gamecraft_board", BUILDING, "godot");
        assert!(
            maze.zip(building).is_some_and(|(c, b)| b.contains_rect(c)),
            "maze should sit in Building"
        );
    }
}
