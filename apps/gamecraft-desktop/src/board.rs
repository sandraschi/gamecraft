//! Board mode (F4): the games as a kanban board, one swimlane per runtime.
//!
//! The model and its rules live in `gamecraft_mcp::board`, shared with
//! `gamecraft-cli board` and the `board.*` registry commands (MCP too): columns
//! Backlog, Building, Testing, Verified, Approved; a game's column follows its
//! gate unless placed by hand; nothing reaches Verified or Approved without a
//! passing gate. This file is the view: the craft suite's kanban widget
//! (`craft_biz_ui::kanban`), undo, idea editing and Make Game.
//!
//! Make Game turns a Godot idea into a game: the idea's title goes to the model
//! as the prompt (the same path as `gamecraft-cli new --prompt`), and once the
//! game is written the idea leaves the board and the new game's card takes its
//! place. three.js and Bevy games are written by hand or by an agent (Help).

use crate::state::{DepotGame, DesktopState, GameKind};
use craft_biz_ui::kanban::{self, Card, Column, Event, Lane};
use craft_biz_ui::Tone;
use gamecraft_mcp::board::{
    self as model, BoardFile, APPROVED, BACKLOG, BUILDING, TESTING, VERIFIED,
};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

/// Undo depth.
const UNDO_CAP: usize = 32;

/// A game being made from an idea on a worker thread.
#[derive(Debug)]
pub(crate) struct MakeJob {
    /// The idea being made.
    idea: u32,
    /// Its title, for status lines.
    title: String,
    /// Godot slugs before the run, to find the new game afterwards.
    before: Vec<String>,
    /// The generator's summary, or why it failed.
    rx: Receiver<Result<String, String>>,
}

/// Board view state: the file, where it lives, undo, selection, idea editing.
#[derive(Debug, Default)]
pub(crate) struct BoardState {
    /// Current placements and ideas.
    pub(crate) file: BoardFile,
    /// Repo root `board.json` lives in (`None` in tests or outside the repo).
    pub(crate) root: Option<PathBuf>,
    /// Earlier versions for Ctrl+Z on the board.
    undo: Vec<BoardFile>,
    /// Selected card id.
    pub(crate) selected: Option<String>,
    /// Title being typed for a new idea.
    pub(crate) draft: String,
    /// Idea being made into a game, if any.
    pub(crate) make: Option<MakeJob>,
}

impl BoardState {
    /// Load `board.json` from the repo root, or start empty.
    #[must_use]
    pub(crate) fn load() -> Self {
        let root = gamecraft_mcp::catalog::find_root(None);
        let file = root.as_deref().map_or_default(model::load);
        Self {
            file,
            root,
            ..Self::default()
        }
    }

    /// Re-read `board.json` (after a palette `board.*` command), keeping the selection.
    pub(crate) fn reload(&mut self) {
        if let Some(root) = &self.root {
            self.file = model::load(root);
        }
    }

    /// Remember the current file for undo, then let `change` edit it.
    fn edit<R>(&mut self, change: impl FnOnce(&mut BoardFile) -> R) -> R {
        let before = self.file.clone();
        let out = change(&mut self.file);
        if self.file != before {
            self.undo.push(before);
            if self.undo.len() > UNDO_CAP {
                self.undo.remove(0);
            }
        }
        out
    }

    /// Write `board.json`.
    fn save(&self) -> Result<(), String> {
        self.root
            .as_deref()
            .map_or(Ok(()), |root| model::save(root, &self.file))
    }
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

/// Every card: games first (catalog order), then ideas. `making` marks the idea
/// being made.
#[must_use]
pub(crate) fn cards(
    games: &[DepotGame],
    file: &BoardFile,
    filter: &str,
    making: Option<u32>,
) -> Vec<Card> {
    let needle = filter.trim().to_lowercase();
    let hit = |text: &str| needle.is_empty() || text.to_lowercase().contains(needle.as_str());
    let mut out = Vec::new();
    for game in games {
        if !(hit(game.title.as_str()) || hit(game.slug.as_str()) || hit(game.group.as_str())) {
            continue;
        }
        let column = model::column_for(game, file);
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
            id: model::game_id(game),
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
            id: model::idea_card(idea.id),
            column: idea.column.clone(),
            lane: idea.lane.clone(),
            key: format!("IDEA-{}", idea.id),
            title: idea.title.clone(),
            tags: vec![("idea".to_string(), Tone::Violet)],
            accent: Tone::Violet,
            badge: (making == Some(idea.id)).then(|| ("making".to_string(), Tone::Warn)),
            ..Card::default()
        });
    }
    out
}

/// Turn one board event into a change. Returns a status line, if any.
pub(crate) fn apply(board: &mut BoardState, games: &[DepotGame], event: &Event) -> Option<String> {
    match event {
        Event::Moved {
            card, to, to_lane, ..
        } => {
            let lane = (!to_lane.is_empty()).then_some(to_lane.as_str());
            let moved = board.edit(|f| model::move_card(games, f, card, to, lane));
            Some(moved.unwrap_or_else(|reason| reason))
        }
        Event::Refused { reason, .. } => Some(reason.clone()),
        Event::Select(id) => {
            board.selected = Some(id.clone());
            None
        }
        Event::Add { column, lane } => {
            let title = if board.draft.trim().is_empty() {
                format!("New idea {}", model::next_idea_id(&board.file))
            } else {
                board.draft.trim().to_string()
            };
            let lane = if lane.is_empty() {
                GameKind::Godot.as_str()
            } else {
                lane.as_str()
            };
            let id = board.edit(|f| model::add_idea(f, title.as_str(), lane, column));
            board.draft.clear();
            board.selected = Some(model::idea_card(id));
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

/// The model settings from App settings, resolved the way `gamecraft-cli new` does.
fn llm_config(
    cfg: &gamecraft_core::config::AppConfig,
) -> Result<gamecraft_forge::llm::LlmConfig, String> {
    let model = cfg.effective_model();
    let mut config = if cfg.provider == "auto" || cfg.provider.trim().is_empty() {
        gamecraft_forge::llm::auto(model)?
    } else {
        gamecraft_forge::llm::LlmConfig::new(cfg.provider.as_str(), model)?
    };
    if !cfg.ollama_endpoint.trim().is_empty() {
        config = config.at(cfg.ollama_endpoint.as_str());
    }
    Ok(config)
}

/// Start making the selected Godot idea into a game on a worker thread.
fn make_game(state: &mut DesktopState, id: u32) {
    if state.board.make.is_some() {
        state.status = "a game is already being made".to_string();
        return;
    }
    let Some(idea) = state.board.file.ideas.iter().find(|i| i.id == id).cloned() else {
        return;
    };
    let Some(root) = state.board.root.clone() else {
        state.status = "no GameCraft repo found; set GAMECRAFT_ROOT".to_string();
        return;
    };
    let config = match llm_config(&state.app_cfg) {
        Ok(config) => config,
        Err(reason) => {
            state.status = format!("no model to make it with: {reason} (Edit > Preferences)");
            return;
        }
    };
    let before = godot_slugs(&state.depot_games);
    let (tx, rx) = std::sync::mpsc::channel();
    let prompt = idea.title.clone();
    std::thread::spawn(move || {
        let _ = tx.send(gamecraft_forge::create::generate(
            prompt.as_str(),
            &config,
            root.as_path(),
        ));
    });
    state.status = format!(
        "making '{}' (model writes a spec, then the forge builds and replays it)",
        idea.title
    );
    state.board.make = Some(MakeJob {
        idea: id,
        title: idea.title,
        before,
        rx,
    });
}

/// Godot game slugs, to spot the one a run adds.
fn godot_slugs(games: &[DepotGame]) -> Vec<String> {
    games
        .iter()
        .filter(|g| g.kind == GameKind::Godot)
        .map(|g| g.slug.clone())
        .collect()
}

/// Pick up a finished Make Game: on success the idea leaves the board and the
/// new game is selected. Returns true while one is still running.
pub(crate) fn poll_make(state: &mut DesktopState) -> bool {
    let Some(job) = &state.board.make else {
        return false;
    };
    let result = match job.rx.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return true,
        Err(TryRecvError::Disconnected) => {
            Err("the generator thread ended without a result".into())
        }
    };
    let Some(job) = state.board.make.take() else {
        return false;
    };
    match result {
        Ok(summary) => {
            state.rediscover();
            let new = state
                .depot_games
                .iter()
                .position(|g| g.kind == GameKind::Godot && !job.before.contains(&g.slug));
            state.board.edit(|f| model::remove_idea(f, job.idea));
            if let Err(reason) = state.board.save() {
                state.status = reason;
                return false;
            }
            if let Some(index) = new {
                state.load_depot(index);
                state.board.selected = state.depot_games.get(index).map(model::game_id);
            }
            state.status = format!("made '{}': {summary}", job.title);
        }
        Err(reason) => {
            state.status = format!("could not make '{}': {reason}", job.title);
        }
    }
    false
}

/// Header row: counts, the idea editor and the selected idea's controls.
fn header(state: &mut DesktopState, ui: &mut egui::Ui) {
    let total = state.depot_games.len();
    let approved = state
        .depot_games
        .iter()
        .filter(|g| model::column_for(g, &state.board.file) == APPROVED)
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
        if let Some(id) = state.board.selected.as_deref().and_then(model::idea_id) {
            idea_controls(state, row, id);
        }
    });
}

/// Title, Make Game and Delete for the selected idea.
fn idea_controls(state: &mut DesktopState, row: &mut egui::Ui, id: u32) {
    let Some(idea) = state.board.file.ideas.iter().find(|i| i.id == id).cloned() else {
        return;
    };
    row.separator();
    row.label(egui::RichText::new(idea.title.as_str()).strong());
    let making = state.board.make.is_some();
    let godot = idea.lane == GameKind::Godot.as_str();
    let tip = if godot {
        "The model writes a GameSpec from this title, the forge builds it and replays it to the goal. Uses the model in Edit > Preferences."
    } else {
        "Only Godot games are made from a prompt. three.js and Bevy games are written by hand or by an agent: Help > GameCraft Guide."
    };
    if row
        .add_enabled(godot && !making, egui::Button::new("Make game"))
        .on_hover_text(tip)
        .on_disabled_hover_text(tip)
        .clicked()
    {
        make_game(state, id);
    }
    if making {
        row.spinner();
    }
    if row
        .add_enabled(!making, egui::Button::new("Delete idea"))
        .clicked()
    {
        state.board.edit(|f| model::remove_idea(f, id));
        state.board.selected = None;
        save(state);
    }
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
            if let Some(index) = state
                .depot_games
                .iter()
                .position(|g| model::game_id(g) == *id)
            {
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
    let making = state.board.make.as_ref().map(|j| j.idea);
    let cards = cards(
        state.depot_games.as_slice(),
        &state.board.file,
        state.depot_filter.as_str(),
        making,
    );
    let games = state.depot_games.clone();
    let rule = move |card: &Card, to: &str| {
        let idea = model::idea_id(card.id.as_str()).is_some();
        let pass = games
            .iter()
            .any(|g| model::game_id(g) == card.id && model::passes(g));
        model::allow(idea, pass, to)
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
    use egui_kittest::kittest::{NodeT, Queryable};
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
    fn moves_and_undo_go_through_the_shared_rules() {
        let games = vec![game("c", Some(true)), game("a", None)];
        let mut board = BoardState::default();
        apply(&mut board, &games, &moved("godot/c", APPROVED));
        assert_eq!(
            board.file.placed.get("godot/c").map(String::as_str),
            Some(APPROVED)
        );
        // Refused by the shared rule: no passing gate.
        let line = apply(&mut board, &games, &moved("godot/a", APPROVED));
        assert!(line.is_some_and(|l| l.contains("passing gate")));
        assert!(!board.file.placed.contains_key("godot/a"));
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
        assert_eq!(board.selected.as_deref(), Some("idea:1"));
        assert_eq!(
            board.file.ideas.first().map(|i| i.column.as_str()),
            Some(BACKLOG)
        );
        apply(&mut board, &[], &moved("idea:1", BUILDING));
        let cards = cards(&[], &board.file, "", Some(1));
        assert_eq!(cards.len(), 1);
        assert_eq!(cards.first().map(|c| c.column.as_str()), Some(BUILDING));
        assert_eq!(cards.first().map(|c| c.lane.as_str()), Some("godot"));
        assert!(cards
            .first()
            .and_then(|c| c.badge.as_ref())
            .is_some_and(|(b, _)| b == "making"));
    }

    #[test]
    fn filter_narrows_cards() {
        let games = vec![game("pong", Some(true)), game("maze", None)];
        let cards = cards(&games, &BoardFile::default(), "pon", None);
        assert_eq!(cards.len(), 1);
        assert!(cards.iter().all(|c| c.id == "godot/pong"));
    }

    /// A finished Make Game takes the idea off the board; a failed one keeps it.
    #[test]
    fn finished_make_game_removes_the_idea_and_failure_keeps_it() {
        let mut state = DesktopState::from_text(
            "[gd_scene format=3]\n\n[node name=\"Root\" type=\"Node3D\"]\n",
            "uid://make-done",
        );
        state.board = BoardState::default();
        let id = model::add_idea(&mut state.board.file, "storm keeper", "godot", BACKLOG);
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err("model offline".to_string()));
        state.board.make = Some(MakeJob {
            idea: id,
            title: "storm keeper".into(),
            before: Vec::new(),
            rx,
        });
        assert!(!poll_make(&mut state));
        assert!(state.status.contains("could not make"));
        assert_eq!(state.board.file.ideas.len(), 1);
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok("built and replayed".to_string()));
        state.board.make = Some(MakeJob {
            idea: id,
            title: "storm keeper".into(),
            before: Vec::new(),
            rx,
        });
        assert!(!poll_make(&mut state));
        assert_eq!(state.board.file.ideas.len(), 0);
        assert!(state.status.contains("made 'storm keeper'"));
        assert!(state.board.make.is_none());
    }

    #[test]
    fn make_game_is_offered_for_godot_ideas_only() {
        let mut state = DesktopState::from_text(
            "[gd_scene format=3]\n\n[node name=\"Root\" type=\"Node3D\"]\n",
            "uid://make",
        );
        state.board = BoardState::default();
        model::add_idea(&mut state.board.file, "web thing", "web", BACKLOG);
        state.board.selected = Some("idea:1".into());
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1400.0, 500.0))
            .build_ui_state(
                |ui, state: &mut DesktopState| {
                    if !crate::skin::ensure_fonts(ui.ctx()) {
                        return;
                    }
                    crate::skin::apply(ui.ctx(), &state.skin);
                    show(state, ui);
                },
                state,
            );
        harness.run();
        let button = harness.get_by_label("Make game");
        assert!(button.accesskit_node().is_disabled());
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
                    if !crate::skin::ensure_fonts(ui.ctx()) {
                        return;
                    }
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
        // Testing is reachable too (the column constant is shared with the CLI).
        assert!(kanban::cell_rect(&harness.ctx, "gamecraft_board", TESTING, "web").is_some());
    }
}
