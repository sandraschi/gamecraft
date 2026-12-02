//! One table of keyboard shortcuts. The menus print it, Help > Keyboard Shortcuts
//! lists it and [`handle`] dispatches it, so the three cannot drift apart.

use crate::menu::Action;
use crate::state::DesktopState;

/// Ctrl (Cmd on macOS).
const CMD: egui::Modifiers = egui::Modifiers::COMMAND;
/// Ctrl+Shift (Cmd+Shift on macOS).
const CMD_SHIFT: egui::Modifiers = egui::Modifiers {
    shift: true,
    ..egui::Modifiers::COMMAND
};
/// No modifier.
const NONE: egui::Modifiers = egui::Modifiers::NONE;

/// One bound shortcut.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shortcut {
    /// What it does.
    pub(crate) action: Action,
    /// Modifiers that must be held.
    pub(crate) mods: egui::Modifiers,
    /// The key.
    pub(crate) key: egui::Key,
    /// How menus and the shortcuts window print it.
    pub(crate) text: &'static str,
}

/// Every shortcut the shell dispatches itself. Shift variants come before their
/// plain twins: egui lets a plain Ctrl+S pattern match a Ctrl+Shift+S press.
pub(crate) const SHORTCUTS: [Shortcut; 15] = [
    sc(Action::SaveAs, CMD_SHIFT, egui::Key::S, "Ctrl+Shift+S"),
    sc(Action::OpenScene, CMD, egui::Key::O, "Ctrl+O"),
    sc(Action::Save, CMD, egui::Key::S, "Ctrl+S"),
    sc(Action::ExportGltf, CMD, egui::Key::E, "Ctrl+E"),
    sc(Action::Quit, CMD, egui::Key::Q, "Ctrl+Q"),
    sc(Action::Undo, CMD, egui::Key::Z, "Ctrl+Z"),
    sc(Action::Redo, CMD, egui::Key::Y, "Ctrl+Y"),
    sc(Action::Preferences, CMD, egui::Key::Comma, "Ctrl+,"),
    sc(Action::ToggleSidebar, CMD, egui::Key::B, "Ctrl+B"),
    sc(Action::ShowLibrary, NONE, egui::Key::F2, "F2"),
    sc(Action::ShowEditor, NONE, egui::Key::F3, "F3"),
    sc(Action::ShowBoard, NONE, egui::Key::F4, "F4"),
    sc(Action::Guide, NONE, egui::Key::F1, "F1"),
    sc(Action::Shortcuts, CMD, egui::Key::Slash, "Ctrl+/"),
    sc(Action::StopGame, CMD_SHIFT, egui::Key::F5, "Ctrl+Shift+F5"),
];

/// Const constructor for the table.
const fn sc(action: Action, mods: egui::Modifiers, key: egui::Key, text: &'static str) -> Shortcut {
    Shortcut {
        action,
        mods,
        key,
        text,
    }
}

/// Keys handled elsewhere (egui itself, the library, the palette, the viewport).
/// Listed in the shortcuts window so it shows everything a player can press.
pub(crate) const OTHER_KEYS: [(&str, &str); 12] = [
    ("Ctrl+Shift+P", "Command palette (every registry command)"),
    ("Enter", "Library: play the selected game"),
    (
        "Arrow keys",
        "Library: move the selection (folded categories are skipped)",
    ),
    ("/", "Focus the game filter; Esc clears it"),
    ("Double-click", "A card or a sidebar row: play that game"),
    ("Ctrl + mouse wheel", "Zoom the whole interface"),
    ("Ctrl+= / Ctrl+-", "Zoom in / out (View menu)"),
    ("Ctrl+0", "Reset zoom to 100 %"),
    ("Drag / wheel", "Editor viewport: orbit / zoom the camera"),
    ("Esc", "Close the inline command search in the top bar"),
    (
        "Gamepad A / B",
        "Play the selected game / select the scene root",
    ),
    (
        "Gamepad D-pad",
        "Move the game selection; left stick orbits",
    ),
];

/// Printed shortcut for an action, if it has one.
#[must_use]
pub(crate) fn text_for(action: Action) -> Option<&'static str> {
    SHORTCUTS
        .iter()
        .find(|s| s.action == action)
        .map(|s| s.text)
}

/// Run every shortcut pressed this frame. Settings dialogs keep their keys to
/// themselves, so typing into a key field cannot quit the app.
pub(crate) fn handle(state: &mut DesktopState, ctx: &egui::Context) {
    if state.dialog.is_some() {
        return;
    }
    for s in SHORTCUTS {
        if ctx.input_mut(|i| i.consume_key(s.mods, s.key)) {
            crate::menu::run(state, s.action, ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_shortcuts_share_a_key() {
        for (i, a) in SHORTCUTS.iter().enumerate() {
            for b in SHORTCUTS.iter().skip(i + 1) {
                assert!(
                    !(a.key == b.key && a.mods == b.mods),
                    "{} and {} are both bound",
                    a.text,
                    b.text
                );
                assert_ne!(a.action, b.action, "{} bound twice", a.text);
            }
        }
    }

    #[test]
    fn shell_shortcuts_do_not_shadow_registry_shortcuts() {
        for spec in gamecraft_mcp::registry::COMMANDS {
            if let Some(text) = spec.shortcut {
                assert!(
                    SHORTCUTS.iter().all(|s| s.text != text),
                    "{text} is both a shell and a registry shortcut"
                );
            }
        }
    }

    #[test]
    fn a_shift_variant_is_checked_before_its_plain_twin() {
        for (i, a) in SHORTCUTS.iter().enumerate() {
            if !a.mods.shift {
                continue;
            }
            let plain = SHORTCUTS
                .iter()
                .position(|b| b.key == a.key && !b.mods.shift && b.mods.command == a.mods.command);
            if let Some(p) = plain {
                assert!(i < p, "{} must come before its plain twin", a.text);
            }
        }
    }
}
