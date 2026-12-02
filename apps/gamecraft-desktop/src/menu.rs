//! The top menu bar, laid out per the craft menu bar standard:
//! File, Edit, View, then the `GameCraft` menus Insert, Game and Commands, then
//! Window and Help. Every item that has a shortcut prints it, and every item and
//! shortcut runs through [`run`], so a menu click and a key press cannot differ.
//!
//! Switching between open menus by hovering is egui 0.37's own `MenuBar`
//! behaviour; `tests::hovering_another_title_switches_the_open_menu` proves it.

use crate::state::{DesktopState, Dialog};
use gamecraft_mcp::registry;

/// Node types offered by Insert > Node.
pub(crate) const ADDABLE: [&str; 5] = [
    "Node3D",
    "StaticBody3D",
    "RigidBody3D",
    "CollisionShape3D",
    "MeshInstance3D",
];

/// Everything the menus and shortcuts can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// Pick a `GameSpec` JSON and open `game.create` with it in the palette.
    NewGameFromSpec,
    /// Native open dialog for a Godot scene.
    OpenScene,
    /// Re-read the current scene file.
    Reload,
    /// Save over the current file (refuses generated depot scenes).
    Save,
    /// Save to a new file.
    SaveAs,
    /// Export the scene as glTF.
    ExportGltf,
    /// Close the window.
    Quit,
    /// Undo one scene edit.
    Undo,
    /// Redo one scene edit.
    Redo,
    /// Select the scene root.
    SelectRoot,
    /// Provider, model, keys, binaries.
    Preferences,
    /// Library mode (cards and detail).
    ShowLibrary,
    /// Editor mode (scene tree, viewport, inspector).
    ShowEditor,
    /// Board mode (kanban of every game and idea).
    ShowBoard,
    /// Show or hide the games sidebar.
    ToggleSidebar,
    /// Fold every category.
    CollapseAll,
    /// Re-read every game folder (new games appear).
    Rescan,
    /// Unfold every category.
    ExpandAll,
    /// Interface zoom +10 %.
    ZoomIn,
    /// Interface zoom -10 %.
    ZoomOut,
    /// Interface zoom 100 %.
    ZoomReset,
    /// Dark theme.
    ThemeDark,
    /// Light theme.
    ThemeLight,
    /// Play the selected game.
    Play,
    /// Let the selected game play itself.
    Demo,
    /// Run the selected game's gate.
    RunTests,
    /// Next game in the visible order.
    NextGame,
    /// Previous game in the visible order.
    PrevGame,
    /// Per-game overlay settings.
    GameSettings,
    /// Close the game this window started.
    StopGame,
    /// Show the selected game's folder.
    OpenGameFolder,
    /// Command palette window.
    Palette,
    /// Forget dragged panel sizes.
    ResetLayout,
    /// Reset the orbit camera.
    ResetCamera,
    /// The `GameCraft` guide.
    Guide,
    /// The guide, opened on the first walkthrough.
    Walkthrough,
    /// The guide, opened on making a new game.
    MakingGames,
    /// Keyboard shortcuts window.
    Shortcuts,
    /// Project files and docs window.
    Docs,
    /// Licenses and notices window.
    Licenses,
    /// About window.
    About,
}

/// Run one action. Menu clicks and shortcuts both land here.
pub(crate) fn run(state: &mut DesktopState, action: Action, ctx: &egui::Context) {
    match action {
        Action::NewGameFromSpec => new_game_from_spec(state),
        Action::OpenScene => {
            if let Some(path) = crate::view::pick_scene() {
                state.load_from_path(path.as_path());
                state.remember_recent(path.as_path());
                state.library = false;
            }
        }
        Action::Reload => state.reload(),
        Action::Save => save(state),
        Action::SaveAs => {
            if let Some(path) = crate::view::save_scene_as(state.scene_path.as_ref()) {
                state.save_to_path(path.as_path());
            }
        }
        Action::ExportGltf => {
            if let Some(path) = crate::view::export_gltf_as(state.scene_path.as_ref()) {
                state.export_gltf(path.as_path());
            }
        }
        Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        Action::Undo => state.undo(),
        Action::Redo => state.redo(),
        Action::SelectRoot => state.selected = state.graph.root,
        Action::Preferences => state.dialog = Some(Dialog::AppSettings),
        Action::ShowLibrary | Action::ShowEditor | Action::ShowBoard => {
            state.library = action != Action::ShowEditor;
            state.board_mode = action == Action::ShowBoard;
        }
        Action::ToggleSidebar => state.sidebar_open = !state.sidebar_open,
        Action::CollapseAll => state.collapsed = state.categories().into_iter().collect(),
        Action::ExpandAll => state.collapsed.clear(),
        Action::Rescan => state.rediscover(),
        Action::ZoomIn => ctx.set_zoom_factor((ctx.zoom_factor() + 0.1).min(2.4)),
        Action::ZoomOut => ctx.set_zoom_factor((ctx.zoom_factor() - 0.1).max(0.6)),
        Action::ZoomReset => ctx.set_zoom_factor(1.0),
        Action::ThemeDark | Action::ThemeLight => {
            crate::skin::set_light(state, action == Action::ThemeLight);
            crate::skin::apply(ctx, &state.skin);
        }
        _ => run_game_or_help(state, action),
    }
}

/// Game, Window and Help actions (split out to keep [`run`] readable).
fn run_game_or_help(state: &mut DesktopState, action: Action) {
    match action {
        Action::Play => state.start_game(),
        Action::Demo => state.start_game_demo(),
        Action::RunTests => state.run_tests(),
        Action::NextGame => state.step_selection(1),
        Action::PrevGame => state.step_selection(-1),
        Action::GameSettings => {
            if state.selected_game.is_some() {
                state.dialog = Some(Dialog::GameOverlay);
            } else {
                state.status = "pick a game first".to_string();
            }
        }
        Action::StopGame => {
            state.status = if state.stop_game() {
                "game closed".to_string()
            } else {
                "no game started from here is running".to_string()
            };
        }
        Action::OpenGameFolder => state.open_folder(),
        Action::Palette => state.palette.open = true,
        Action::ResetLayout => state.layout_gen = state.layout_gen.wrapping_add(1),
        Action::ResetCamera => state.reset_camera(),
        Action::Guide => state.help.open_guide(None),
        Action::Walkthrough => state.help.open_guide(Some(crate::help::TOPIC_WALKTHROUGH)),
        Action::MakingGames => state.help.open_guide(Some(crate::help::TOPIC_MAKE)),
        Action::Shortcuts => state.help.shortcuts_open = true,
        Action::Docs => state.help.docs_open = true,
        Action::Licenses => state.help.licenses_open = true,
        Action::About => state.help.about_open = true,
        _ => {}
    }
}

/// File > Save: write over the current file, except generated depot scenes
/// (AGENTS.md: never hand-edit `depot/`; regenerate it). Those go to Save As.
fn save(state: &mut DesktopState) {
    let Some(path) = state.scene_path.clone() else {
        run_save_as(state);
        return;
    };
    let generated = path
        .components()
        .any(|c| c.as_os_str().eq_ignore_ascii_case("depot"));
    if generated {
        state.status =
            "depot scenes are generated by the forge; use Save As to keep your edit".to_string();
        return;
    }
    state.save_to_path(path.as_path());
}

/// Save As without a context (Save falls back to it for an unsaved scene).
fn run_save_as(state: &mut DesktopState) {
    if let Some(path) = crate::view::save_scene_as(state.scene_path.as_ref()) {
        state.save_to_path(path.as_path());
    }
}

/// File > New Game > From spec file: read a `GameSpec` JSON and open the
/// `game.create` command with it in the palette, so the build runs through the
/// same registry as the CLI and MCP and the user sees the result there.
fn new_game_from_spec(state: &mut DesktopState) {
    let Some(path) = rfd::FileDialog::new()
        .set_title("GameSpec to build")
        .add_filter("GameSpec JSON", &["json"])
        .pick_file()
    else {
        return;
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) => {
            state.status = format!("cannot read {}: {err}", path.display());
            return;
        }
    };
    let spec: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(err) => {
            state.status = format!("{} is not JSON: {err}", path.display());
            return;
        }
    };
    open_create(state, &serde_json::json!({ "spec": spec }));
}

/// Open the palette on `game.create` with these params, ready to Run.
pub(crate) fn open_create(state: &mut DesktopState, params: &serde_json::Value) {
    if let Some(spec) = registry::find("game.create") {
        state.palette.select(spec);
        state.palette.params =
            serde_json::to_string_pretty(params).unwrap_or_else(|_| params.to_string());
        state.palette.open = true;
    }
}

/// A menu item: label, its shortcut if any, enabled flag. Returns true when clicked.
fn item(menu: &mut egui::Ui, label: &str, action: Action, enabled: bool) -> bool {
    let mut button = egui::Button::new(label);
    if let Some(keys) = crate::shortcuts::text_for(action) {
        button = button.shortcut_text(keys);
    }
    let clicked = menu.add_enabled(enabled, button).clicked();
    if clicked {
        menu.close();
    }
    clicked
}

/// The whole bar. Collects at most one action per frame and runs it afterwards,
/// so no menu closure borrows the state while the action mutates it.
pub(crate) fn menu_bar(state: &mut DesktopState, ui: &mut egui::Ui) {
    let mut chosen: Option<Action> = None;
    let mut add_node: Option<&'static str> = None;
    let mut recent: Option<std::path::PathBuf> = None;
    let mut command: Option<&'static str> = None;
    egui::MenuBar::new().ui(ui, |bar| {
        bar.menu_button("File", |m| file_menu(state, m, &mut chosen, &mut recent));
        bar.menu_button("Edit", |m| edit_menu(state, m, &mut chosen));
        bar.menu_button("View", |m| view_menu(state, m, &mut chosen));
        bar.menu_button("Insert", |m| {
            m.label(egui::RichText::new("Add under the selected node").small());
            for node_type in ADDABLE {
                if m.button(node_type).clicked() {
                    add_node = Some(node_type);
                    m.close();
                }
            }
        });
        bar.menu_button("Game", |m| game_menu(state, m, &mut chosen));
        bar.menu_button("Commands", |m| {
            if item(m, "Command Palette...", Action::Palette, true) {
                chosen = Some(Action::Palette);
            }
            m.separator();
            for spec in registry::COMMANDS {
                let mut button = egui::Button::new(spec.menu.replace('/', " > "));
                if let Some(keys) = spec.shortcut {
                    button = button.shortcut_text(keys);
                }
                if m.add(button).on_hover_text(spec.summary).clicked() {
                    command = Some(spec.id);
                    m.close();
                }
            }
        });
        bar.menu_button("Window", |m| window_menu(state, m, &mut chosen));
        bar.menu_button("Help", |m| help_menu(m, &mut chosen));
    });
    if let Some(node_type) = add_node {
        state.add_node(node_type);
        state.library = false;
    }
    if let Some(path) = recent {
        if path.is_file() {
            state.load_from_path(path.as_path());
            state.remember_recent(path.as_path());
            state.library = false;
        } else {
            state.recent.retain(|p| p != &path);
            state.status = format!("{} is gone; removed from recent", path.display());
        }
    }
    if let Some(id) = command.and_then(registry::find) {
        state.palette.select(id);
        state.palette.open = true;
    }
    if let Some(action) = chosen {
        run(state, action, ui.ctx());
    }
}

/// File menu.
fn file_menu(
    state: &DesktopState,
    m: &mut egui::Ui,
    chosen: &mut Option<Action>,
    recent: &mut Option<std::path::PathBuf>,
) {
    m.menu_button("New Game", |sub| {
        if item(sub, "How to make a game...", Action::MakingGames, true) {
            *chosen = Some(Action::MakingGames);
        }
        if item(sub, "From spec file...", Action::NewGameFromSpec, true) {
            *chosen = Some(Action::NewGameFromSpec);
        }
    });
    if item(m, "Open Scene...", Action::OpenScene, true) {
        *chosen = Some(Action::OpenScene);
    }
    m.menu_button("Open Recent", |sub| {
        if state.recent.is_empty() {
            sub.label("No recent scenes");
        }
        for path in &state.recent {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            let parent = path
                .parent()
                .and_then(|p| p.file_name())
                .map_or_default(|n| n.to_string_lossy().into_owned());
            if sub
                .button(format!("{parent}/{name}"))
                .on_hover_text(path.display().to_string())
                .clicked()
            {
                *recent = Some(path.clone());
                sub.close();
            }
        }
    });
    if item(m, "Reload", Action::Reload, state.scene_path.is_some()) {
        *chosen = Some(Action::Reload);
    }
    if item(m, "Save", Action::Save, true) {
        *chosen = Some(Action::Save);
    }
    if item(m, "Save As...", Action::SaveAs, true) {
        *chosen = Some(Action::SaveAs);
    }
    m.separator();
    if item(m, "Export glTF...", Action::ExportGltf, true) {
        *chosen = Some(Action::ExportGltf);
    }
    m.separator();
    if item(m, "Quit", Action::Quit, true) {
        *chosen = Some(Action::Quit);
    }
}

/// Edit menu.
fn edit_menu(state: &DesktopState, m: &mut egui::Ui, chosen: &mut Option<Action>) {
    if item(m, "Undo", Action::Undo, state.stack.undo_len() > 0) {
        *chosen = Some(Action::Undo);
    }
    if item(m, "Redo", Action::Redo, state.stack.redo_len() > 0) {
        *chosen = Some(Action::Redo);
    }
    m.separator();
    if item(m, "Select Scene Root", Action::SelectRoot, true) {
        *chosen = Some(Action::SelectRoot);
    }
    m.separator();
    if item(m, "Preferences...", Action::Preferences, true) {
        *chosen = Some(Action::Preferences);
    }
}

/// View menu.
fn view_menu(state: &mut DesktopState, m: &mut egui::Ui, chosen: &mut Option<Action>) {
    let pairs = [
        (
            "Library",
            Action::ShowLibrary,
            state.library && !state.board_mode,
        ),
        ("Editor", Action::ShowEditor, !state.library),
        (
            "Board",
            Action::ShowBoard,
            state.library && state.board_mode,
        ),
    ];
    for (label, action, on) in pairs {
        let mut button = egui::Button::new(label).selected(on);
        if let Some(keys) = crate::shortcuts::text_for(action) {
            button = button.shortcut_text(keys);
        }
        if m.add(button).clicked() {
            *chosen = Some(action);
            m.close();
        }
    }
    m.separator();
    let sidebar = egui::Button::new("Games Sidebar")
        .selected(state.sidebar_open)
        .shortcut_text(crate::shortcuts::text_for(Action::ToggleSidebar).unwrap_or_default());
    if m.add(sidebar).clicked() {
        *chosen = Some(Action::ToggleSidebar);
        m.close();
    }
    if item(m, "Collapse All Categories", Action::CollapseAll, true) {
        *chosen = Some(Action::CollapseAll);
    }
    if item(m, "Expand All Categories", Action::ExpandAll, true) {
        *chosen = Some(Action::ExpandAll);
    }
    if item(m, "Rescan Games", Action::Rescan, true) {
        *chosen = Some(Action::Rescan);
    }
    m.separator();
    for (label, action, keys) in [
        ("Zoom In", Action::ZoomIn, "Ctrl+="),
        ("Zoom Out", Action::ZoomOut, "Ctrl+-"),
        ("Reset Zoom (100%)", Action::ZoomReset, "Ctrl+0"),
    ] {
        if m.add(egui::Button::new(label).shortcut_text(keys))
            .clicked()
        {
            *chosen = Some(action);
            m.close();
        }
    }
    m.separator();
    m.label(egui::RichText::new("Editor viewport").small());
    m.checkbox(&mut state.show_meshes, "Meshes (shaded)");
    m.checkbox(&mut state.show_boxes, "AABB boxes (wireframe)");
    m.checkbox(&mut state.show_collision, "Collision colours");
    m.checkbox(&mut state.show_frustum, "Frustum");
    m.checkbox(&mut state.show_axes, "Ground axes");
    m.separator();
    m.menu_button("Interface Theme", |sub| {
        if sub
            .add(egui::Button::new("Dark").selected(!state.light))
            .clicked()
        {
            *chosen = Some(Action::ThemeDark);
            sub.close();
        }
        if sub
            .add(egui::Button::new("Light").selected(state.light))
            .clicked()
        {
            *chosen = Some(Action::ThemeLight);
            sub.close();
        }
    });
    m.menu_button("Skin", |sub| crate::skin::menu(state, sub));
}

/// Game menu: the selected game.
fn game_menu(state: &DesktopState, m: &mut egui::Ui, chosen: &mut Option<Action>) {
    let picked = state.selected_game.is_some();
    let title = state
        .selected_game
        .and_then(|i| state.depot_games.get(i))
        .map_or_else(|| "No game selected".to_string(), |g| g.title.clone());
    m.label(egui::RichText::new(title).strong());
    m.separator();
    if item(m, "Play", Action::Play, picked) {
        *chosen = Some(Action::Play);
    }
    if item(m, "Watch Demo (autoplay)", Action::Demo, picked) {
        *chosen = Some(Action::Demo);
    }
    let running = state.verify_job.is_some();
    if item(m, "Run Tests (gate)", Action::RunTests, picked && !running) {
        *chosen = Some(Action::RunTests);
    }
    m.separator();
    if item(m, "Next Game", Action::NextGame, true) {
        *chosen = Some(Action::NextGame);
    }
    if item(m, "Previous Game", Action::PrevGame, true) {
        *chosen = Some(Action::PrevGame);
    }
    m.separator();
    if item(m, "Game Settings...", Action::GameSettings, picked) {
        *chosen = Some(Action::GameSettings);
    }
    if item(m, "Stop Game", Action::StopGame, state.game_child.is_some()) {
        *chosen = Some(Action::StopGame);
    }
    if item(m, "Open Game Folder", Action::OpenGameFolder, picked) {
        *chosen = Some(Action::OpenGameFolder);
    }
}

/// Window menu.
fn window_menu(state: &mut DesktopState, m: &mut egui::Ui, chosen: &mut Option<Action>) {
    if item(m, "Reset Panel Layout", Action::ResetLayout, true) {
        *chosen = Some(Action::ResetLayout);
    }
    if item(m, "Reset Camera", Action::ResetCamera, true) {
        *chosen = Some(Action::ResetCamera);
    }
    m.separator();
    let sidebar = egui::Button::new("Games Sidebar")
        .selected(state.sidebar_open)
        .shortcut_text(crate::shortcuts::text_for(Action::ToggleSidebar).unwrap_or_default());
    if m.add(sidebar).clicked() {
        *chosen = Some(Action::ToggleSidebar);
        m.close();
    }
    if m.add(
        egui::Button::new("Command Palette")
            .selected(state.palette.open)
            .shortcut_text("Ctrl+Shift+P"),
    )
    .clicked()
    {
        state.palette.open = !state.palette.open;
        m.close();
    }
    m.separator();
    m.label(egui::RichText::new("Editor trace").small());
    m.checkbox(&mut state.recording, "Record Trace");
    m.checkbox(&mut state.follow, "Follow Newest Frame");
}

/// Help menu: the guide, then the standard five.
fn help_menu(m: &mut egui::Ui, chosen: &mut Option<Action>) {
    if item(m, "GameCraft Guide...", Action::Guide, true) {
        *chosen = Some(Action::Guide);
    }
    if item(m, "First Walkthrough...", Action::Walkthrough, true) {
        *chosen = Some(Action::Walkthrough);
    }
    if item(m, "Making a New Game...", Action::MakingGames, true) {
        *chosen = Some(Action::MakingGames);
    }
    m.separator();
    if m.add(egui::Button::new("Command Palette...").shortcut_text("Ctrl+Shift+P"))
        .clicked()
    {
        *chosen = Some(Action::Palette);
        m.close();
    }
    if item(m, "Keyboard Shortcuts...", Action::Shortcuts, true) {
        *chosen = Some(Action::Shortcuts);
    }
    if item(m, "Project Files & Docs...", Action::Docs, true) {
        *chosen = Some(Action::Docs);
    }
    if item(m, "Licenses & Notices...", Action::Licenses, true) {
        *chosen = Some(Action::Licenses);
    }
    m.separator();
    if item(m, "About GameCraft", Action::About, true) {
        *chosen = Some(Action::About);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    fn state() -> DesktopState {
        DesktopState::from_text(
            "[gd_scene format=3]\n\n[node name=\"Root\" type=\"Node3D\"]\n",
            "uid://menu",
        )
    }

    fn harness() -> egui_kittest::Harness<'static, DesktopState> {
        egui_kittest::Harness::builder()
            .with_size(egui::vec2(1000.0, 700.0))
            .build_ui_state(
                |ui, s: &mut DesktopState| {
                    egui::containers::Panel::top("bar").show(ui, |ui| menu_bar(s, ui));
                    crate::help::windows(s, ui.ctx());
                },
                state(),
            )
    }

    #[test]
    fn titles_follow_the_bookend_standard() {
        let h = harness();
        let order = [
            "File", "Edit", "View", "Insert", "Game", "Commands", "Window", "Help",
        ];
        let xs: Vec<f32> = order
            .iter()
            .map(|t| h.get_by_label(t).rect().min.x)
            .collect();
        assert!(
            xs.windows(2).all(|w| w[0] < w[1]),
            "menu titles out of order: {xs:?}"
        );
        assert!(
            h.query_by_label("Security").is_none(),
            "the fake login menu is back"
        );
        assert!(
            h.query_by_label("Settings").is_none(),
            "settings belong under Edit and Game"
        );
    }

    #[test]
    fn help_has_the_standard_five_and_the_guide() {
        let mut h = harness();
        h.get_by_label("Help").click();
        h.run();
        for label in [
            "GameCraft Guide...",
            "Command Palette...",
            "Keyboard Shortcuts...",
            "Project Files & Docs...",
            "Licenses & Notices...",
            "About GameCraft",
        ] {
            assert!(
                h.query_by_label_contains(label).is_some(),
                "Help lacks {label}"
            );
        }
    }

    #[test]
    fn hovering_another_title_switches_the_open_menu() {
        let mut h = harness();
        h.get_by_label("File").click();
        h.run();
        assert!(h.query_by_label_contains("Open Scene...").is_some());
        h.get_by_label("Help").hover();
        h.run();
        h.run();
        assert!(
            h.query_by_label_contains("About GameCraft").is_some(),
            "hovering Help did not open it"
        );
        assert!(
            h.query_by_label_contains("Open Scene...").is_none(),
            "File stayed open"
        );
    }

    #[test]
    fn help_items_open_their_windows() {
        let mut h = harness();
        for (label, window) in [
            ("Keyboard Shortcuts...", "Keyboard Shortcuts"),
            ("Licenses & Notices...", "Licenses & Notices"),
            ("About GameCraft", "About GameCraft"),
            ("GameCraft Guide...", "GameCraft Guide"),
            ("Project Files & Docs...", "Project Files & Docs"),
        ] {
            // Close what the previous item opened: a window may cover the Help title.
            h.state_mut().help = crate::help::Help::default();
            h.run();
            h.get_by_label("Help").click();
            h.run();
            h.get_by_label_contains(label).click();
            h.run();
            assert!(
                h.query_all_by_label(window).count() >= 1,
                "{label} did not open {window}"
            );
        }
    }

    #[test]
    fn view_menu_folds_and_unfolds_every_category() {
        let mut s = state();
        s.depot_games = crate::sidebar::tests_fixture();
        let ctx = egui::Context::default();
        run(&mut s, Action::CollapseAll, &ctx);
        assert_eq!(s.collapsed.len(), s.categories().len());
        assert_eq!(s.visible_sections().len(), 0);
        run(&mut s, Action::ExpandAll, &ctx);
        assert_eq!(s.collapsed.len(), 0);
        assert_ne!(s.visible_sections().len(), 0);
    }

    #[test]
    fn save_refuses_a_generated_depot_scene() {
        let mut s = state();
        s.scene_path = Some(std::path::PathBuf::from("depot/games/maze/main.tscn"));
        save(&mut s);
        assert!(s.status.contains("Save As"), "{}", s.status);
    }
}
