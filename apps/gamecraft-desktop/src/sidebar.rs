//! The games sidebar: one narrow column, one tier of categories, each foldable,
//! the whole column retractable to a thin strip (Ctrl+B, or the arrow buttons).
//! Shown in Library and Editor mode alike.

use crate::state::DesktopState;

/// Width of the strip left when the sidebar is retracted.
const STRIP: f32 = 26.0;

/// Draw the sidebar (or its strip). Call before the other side and central panels.
pub(crate) fn show(state: &mut DesktopState, ui: &mut egui::Ui) {
    if !state.sidebar_open {
        egui::containers::Panel::left("games_sidebar_strip")
            .resizable(false)
            .default_size(STRIP)
            .size_range(STRIP..=STRIP)
            .show(ui, |strip| {
                if strip
                    .button(">")
                    .on_hover_text("Show the games sidebar (Ctrl+B)")
                    .clicked()
                {
                    state.sidebar_open = true;
                }
            });
        return;
    }
    egui::containers::Panel::left(("games_sidebar", state.layout_gen))
        .resizable(true)
        .default_size(200.0)
        .size_range(150.0..=320.0)
        .show(ui, |col| body(state, col));
}

/// Games in one category that pass the filter, in catalog order.
fn members(state: &DesktopState, category: &str) -> Vec<usize> {
    let filter = state.depot_filter.trim().to_lowercase();
    (0..state.depot_games.len())
        .filter(|&i| {
            state.depot_games.get(i).is_some_and(|g| {
                g.group == category && gamecraft_mcp::catalog::matches(g, filter.as_str())
            })
        })
        .collect()
}

fn body(state: &mut DesktopState, ui: &mut egui::Ui) {
    ui.horizontal(|row| {
        row.strong(format!("Games ({})", state.depot_games.len()));
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |right| {
            if right
                .small_button("<")
                .on_hover_text("Hide the sidebar (Ctrl+B)")
                .clicked()
            {
                state.sidebar_open = false;
            }
        });
    });
    let width = ui.available_width() - 28.0;
    crate::library::filter_box(state, ui, width.max(60.0));
    let picked = state.selected_game.is_some();
    ui.horizontal(|row| {
        if row
            .add_enabled(picked, egui::Button::new("Play"))
            .on_hover_text("Play the selected game (Enter)")
            .clicked()
        {
            state.start_game();
        }
        if row
            .add_enabled(picked, egui::Button::new("Demo"))
            .on_hover_text("Watch it play itself (autoplay)")
            .clicked()
        {
            state.start_game_demo();
        }
    });
    ui.separator();
    let mut toggle: Option<String> = None;
    let mut pick: Option<(usize, bool)> = None;
    egui::ScrollArea::vertical()
        .id_salt("games_sidebar_list")
        .auto_shrink([false, false])
        .show(ui, |list| {
            if state.depot_games.is_empty() {
                list.label("No games found. Run inside the GameCraft repo or set GAMECRAFT_ROOT.");
            }
            let mut shown = 0;
            for category in state.categories() {
                let rows = members(state, category.as_str());
                if rows.is_empty() {
                    continue;
                }
                shown += rows.len();
                let open = !state.is_folded(category.as_str());
                let header = egui::CollapsingHeader::new(format!("{category} ({})", rows.len()))
                    .id_salt(("games_category", category.as_str()))
                    .open(Some(open))
                    .show(list, |inner| {
                        for &index in &rows {
                            if let Some(hit) = row(state, inner, index) {
                                pick = Some((index, hit));
                            }
                        }
                    });
                if header.header_response.clicked() && state.depot_filter.trim().is_empty() {
                    toggle = Some(category);
                }
            }
            if shown == 0 && !state.depot_games.is_empty() {
                list.weak("nothing matches the filter");
            }
        });
    if let Some(category) = toggle {
        state.toggle_category(category.as_str());
    }
    if let Some((index, play)) = pick {
        if state.selected_game != Some(index) {
            state.load_depot(index);
        }
        if play {
            state.start_game();
        }
    }
}

/// One game row. Returns `Some(play)` when clicked (`play` on double-click).
fn row(state: &DesktopState, ui: &mut egui::Ui, index: usize) -> Option<bool> {
    let game = state.depot_games.get(index)?;
    let selected = state.selected_game == Some(index);
    let last = match &game.verify {
        Some(v) if v.pass => "last gate passed",
        Some(_) => "last gate failed",
        None => "never verified",
    };
    let response = ui
        .add(egui::Button::selectable(selected, game.title.as_str()).truncate())
        .on_hover_text(format!(
            "{} game, {last}. Double-click to play.",
            game.kind.label()
        ));
    if selected && state.scroll_to_selected {
        response.scroll_to_me(None);
    }
    if response.double_clicked() {
        Some(true)
    } else if response.clicked() {
        Some(false)
    } else {
        None
    }
}

/// Five games over four categories (Puzzles holds a Godot and a Bevy game).
#[cfg(test)]
pub(crate) fn tests_fixture() -> Vec<crate::state::DepotGame> {
    use gamecraft_mcp::catalog::GameKind;
    let g = |kind, slug: &str, title: &str, group: &str| crate::state::DepotGame {
        kind,
        slug: slug.to_string(),
        title: title.to_string(),
        group: group.to_string(),
        description: String::new(),
        dir: std::path::PathBuf::from(slug),
        verify: None,
    };
    vec![
        g(GameKind::Godot, "pong", "Pong", "Arcade"),
        g(GameKind::Godot, "maze", "Maze", "Puzzles"),
        g(GameKind::Web, "hoshi", "Hoshi", "Seek and find"),
        g(GameKind::Web, "bento", "Bento", "Calm puzzles"),
        g(GameKind::Bevy, "bevy-maze", "Bevy Maze", "Puzzles"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    fn state() -> DesktopState {
        let mut s = DesktopState::from_text(
            "[gd_scene format=3]\n\n[node name=\"Root\" type=\"Node3D\"]\n",
            "uid://sidebar",
        );
        s.depot_games = tests_fixture();
        s.collapsed.clear();
        s
    }

    fn harness(s: DesktopState) -> egui_kittest::Harness<'static, DesktopState> {
        egui_kittest::Harness::builder()
            .with_size(egui::vec2(900.0, 600.0))
            .build_ui_state(
                |ui, s: &mut DesktopState| {
                    show(s, ui);
                    egui::containers::CentralPanel::default().show(ui, |_| {});
                },
                s,
            )
    }

    #[test]
    fn categories_are_one_tier_and_merge_across_runtimes() {
        let s = state();
        assert_eq!(
            s.categories(),
            vec!["Arcade", "Puzzles", "Seek and find", "Calm puzzles"]
        );
        let h = harness(s);
        assert!(h.query_by_label_contains("Puzzles (2)").is_some());
        assert!(h.query_by_label("Godot").is_none(), "no runtime tier");
        assert!(
            h.query_by_label_contains("three.js").is_none(),
            "no runtime tier"
        );
    }

    #[test]
    fn clicking_a_category_folds_and_unfolds_it() {
        let mut h = harness(state());
        assert!(h.query_by_label("Pong").is_some());
        h.get_by_label_contains("Arcade (1)").click();
        h.run();
        assert!(h.state().collapsed.contains("Arcade"));
        assert!(h.query_by_label("Pong").is_none(), "folded row still shown");
        assert!(
            h.query_by_label("Hoshi").is_some(),
            "other categories stay open"
        );
        h.get_by_label_contains("Arcade (1)").click();
        h.run();
        assert!(h.query_by_label("Pong").is_some());
    }

    #[test]
    fn a_filter_unfolds_and_narrows() {
        let mut s = state();
        s.collapsed.insert("Puzzles".to_string());
        s.depot_filter = "maze".to_string();
        let h = harness(s);
        assert!(h.query_by_label("Maze").is_some());
        assert!(h.query_by_label("Bevy Maze").is_some());
        assert!(h.query_by_label("Pong").is_none());
    }

    #[test]
    fn folded_categories_leave_the_grid_and_the_arrow_order() {
        let mut s = state();
        s.collapsed.insert("Arcade".to_string());
        let sections = s.visible_sections();
        assert!(sections.iter().all(|(_, g, _)| g != "Arcade"));
        s.selected_game = None;
        s.step_selection(0);
        assert_ne!(s.selected_game, Some(0), "arrows landed on a folded game");
    }

    #[test]
    fn the_sidebar_retracts_to_a_strip_and_comes_back() {
        let mut h = harness(state());
        let wide = h.get_by_label("Pong").rect().width();
        assert!(wide > 0.0);
        h.get_by_label("<").click();
        h.run();
        assert!(!h.state().sidebar_open);
        assert!(h.query_by_label("Pong").is_none());
        h.get_by_label(">").click();
        h.run();
        assert!(h.state().sidebar_open);
        assert!(h.query_by_label("Pong").is_some());
    }

    #[test]
    fn view_state_survives_a_restart() {
        let mut s = state();
        s.sidebar_open = false;
        s.collapsed.insert("Arcade".to_string());
        s.remember_recent(std::path::Path::new("a/main.tscn"));
        s.remember_recent(std::path::Path::new("b/main.tscn"));
        s.remember_recent(std::path::Path::new("a/main.tscn"));
        let mut store = MemStore::default();
        s.save_view(&mut store);
        let mut back = state();
        back.restore_view(&store);
        assert!(!back.sidebar_open);
        assert!(back.collapsed.contains("Arcade"));
        assert_eq!(
            back.recent,
            vec![
                std::path::PathBuf::from("a/main.tscn"),
                std::path::PathBuf::from("b/main.tscn")
            ]
        );
    }

    /// In-memory eframe storage.
    #[derive(Default)]
    struct MemStore(std::collections::HashMap<String, String>);

    impl eframe::Storage for MemStore {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_string(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }
}
