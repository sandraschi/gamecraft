//! `board.*` registry commands: read the board, move cards, add and remove ideas.
//!
//! Same rules as the desktop board (`crate::board`): nothing goes to Verified or
//! Approved without a passing gate, ideas stay in Backlog or Building.

#![allow(clippy::missing_errors_doc)]

use crate::board;
use crate::catalog;
use crate::tools::{fail, repo_root, ToolError, ToolOutcome};
use serde_json::{json, Value};

/// A required string parameter.
fn text<'a>(args: &'a Value, name: &str, example: &str) -> Result<&'a str, ToolError> {
    args.get(name)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            fail(
                "missing_param",
                format!("{name} is required."),
                "See board_show for card ids and columns.",
                example.to_string(),
            )
        })
}

/// Write the board back, as a tool error when it fails.
fn store(root: &std::path::Path, file: &board::BoardFile) -> Result<(), ToolError> {
    board::save(root, file).map_err(|reason| {
        fail(
            "board_not_saved",
            reason,
            "Check that board.json at the repo root is writable.",
            "board_show",
        )
    })
}

/// `board.show`: every column with its cards.
pub fn board_show(args: &Value) -> ToolOutcome {
    let root = repo_root(args)?;
    let games = catalog::discover(root.as_path());
    let file = board::load(root.as_path());
    let snap = board::snapshot(&games, &file);
    let counts: Vec<String> = snap["columns"].as_array().map_or_default(|cols| {
        cols.iter()
            .map(|c| format!("{} {}", c["id"].as_str().unwrap_or(""), c["count"]))
            .collect()
    });
    Ok((format!("Board: {}.", counts.join(", ")), snap))
}

/// `board.move`: move a game or idea to a column.
pub fn board_move(args: &Value) -> ToolOutcome {
    let example = "board_move {\"card\": \"godot/maze\", \"to\": \"approved\"}";
    let root = repo_root(args)?;
    let card = text(args, "card", example)?;
    let to = text(args, "to", example)?;
    let lane = args.get("lane").and_then(Value::as_str);
    let games = catalog::discover(root.as_path());
    let mut file = board::load(root.as_path());
    let summary = board::move_card(&games, &mut file, card, to, lane).map_err(|reason| {
        // A rule refusal and a card that does not resolve need different advice.
        let rule = reason.starts_with("Only") || reason.starts_with("An idea");
        let (code, suggestion) = if rule {
            (
                "move_refused",
                "Verified and Approved need a passing gate (game_verify); ideas stay in backlog or building.",
            )
        } else {
            (
                "unknown_card",
                "Use a card id from board_show: runtime/slug (godot/maze) or idea:N.",
            )
        };
        fail(code, reason, suggestion, "board_show")
    })?;
    store(root.as_path(), &file)?;
    Ok((summary, json!({"card": card, "column": to})))
}

/// `board.add_idea`: a game not made yet.
pub fn board_add_idea(args: &Value) -> ToolOutcome {
    let root = repo_root(args)?;
    let title = text(
        args,
        "title",
        "board_add_idea {\"title\": \"a lighthouse keeper in a storm\"}",
    )?;
    let lane = args.get("lane").and_then(Value::as_str).unwrap_or("godot");
    let column = args
        .get("column")
        .and_then(Value::as_str)
        .unwrap_or(board::BACKLOG);
    let mut file = board::load(root.as_path());
    let id = board::add_idea(&mut file, title, lane, column);
    store(root.as_path(), &file)?;
    let card = board::idea_card(id);
    let idea = file.ideas.iter().find(|i| i.id == id);
    Ok((
        format!("Added idea {card}."),
        json!({"card": card, "idea": idea}),
    ))
}

/// `board.remove_idea`: drop an idea (games are never removed from the board).
pub fn board_remove_idea(args: &Value) -> ToolOutcome {
    let example = "board_remove_idea {\"card\": \"idea:3\"}";
    let root = repo_root(args)?;
    let card = text(args, "card", example)?;
    let Some(id) = board::idea_id(card) else {
        return Err(fail(
            "not_an_idea",
            format!("'{card}' is not an idea card."),
            "Only ideas can be removed; games leave the board when their folder goes.",
            example,
        ));
    };
    let mut file = board::load(root.as_path());
    if !board::remove_idea(&mut file, id) {
        return Err(fail(
            "unknown_idea",
            format!("There is no idea {id}."),
            "List the board to see the idea ids.",
            "board_show",
        ));
    }
    store(root.as_path(), &file)?;
    Ok((format!("Removed idea {card}."), json!({"card": card})))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A throwaway repo root with one web game that passed its gate.
    fn repo() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gc-board-cmds-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let game = dir.join("web").join("games").join("hoshi");
        let _ = std::fs::create_dir_all(&game);
        let _ = std::fs::create_dir_all(dir.join("depot").join("games"));
        let _ = std::fs::write(game.join("index.html"), "<!doctype html>");
        let _ = std::fs::write(
            game.join("game.json"),
            "{\"title\": \"Hoshi\", \"group\": \"Seek and find\"}",
        );
        let _ = std::fs::write(game.join("verify.json"), "{\"pass\": true}");
        let bento = dir.join("web").join("games").join("bento");
        let _ = std::fs::create_dir_all(&bento);
        let _ = std::fs::write(bento.join("game.json"), "{\"title\": \"Bento\"}");
        let _ = std::fs::write(bento.join("index.html"), "<html></html>");
        let _ = std::fs::write(
            bento.join("verify.json"),
            "{\"pass\": false, \"failed\": \"stuck\"}",
        );
        dir
    }

    #[test]
    fn ideas_round_trip_through_the_commands() {
        let root = repo();
        let r = root.to_string_lossy().to_string();
        let added = board_add_idea(&json!({"root": r, "title": "lighthouse", "lane": "web"}));
        assert!(added.is_ok());
        let moved = board_move(&json!({"root": r, "card": "idea:1", "to": "building"}));
        assert!(moved.is_ok());
        let refused = board_move(&json!({"root": r, "card": "idea:1", "to": "approved"}));
        assert!(refused.is_err());
        let shown = board_show(&json!({"root": r})).map(|(_, v)| v);
        assert_eq!(
            shown
                .as_ref()
                .map(|v| v["columns"][1]["cards"][0]["id"].clone())
                .ok(),
            Some(json!("idea:1"))
        );
        assert!(board_remove_idea(&json!({"root": r, "card": "idea:1"})).is_ok());
        assert!(board_remove_idea(&json!({"root": r, "card": "idea:1"})).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn approving_follows_the_gate() {
        let root = repo();
        let r = root.to_string_lossy().to_string();
        let shown = board_show(&json!({"root": r})).map(|(_, v)| v);
        assert_eq!(
            shown
                .as_ref()
                .map(|v| v["columns"][3]["cards"][0]["id"].clone())
                .ok(),
            Some(json!("web/hoshi"))
        );
        assert_eq!(
            shown
                .as_ref()
                .map(|v| v["columns"][2]["cards"][0]["id"].clone())
                .ok(),
            Some(json!("web/bento"))
        );
        let approve = board_move(&json!({"root": r, "card": "hoshi", "to": "approved"}));
        assert!(approve.is_ok(), "{:?}", approve.err().map(|e| e.message));
        let refuse = board_move(&json!({"root": r, "card": "web/bento", "to": "approved"}));
        assert!(refuse.is_err());
        let file = board::load(root.as_path());
        assert_eq!(
            file.placed.get("web/hoshi").map(String::as_str),
            Some(board::APPROVED)
        );
        assert!(!file.placed.contains_key("web/bento"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
