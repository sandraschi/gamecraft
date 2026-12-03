//! Skins: the craft suite's skin engine (`craft_biz_ui::skins`) wired into the shell.
//!
//! The skin owns the egui visuals, the backdrop painted behind the library and
//! the board, the frame drawn around each game card and the colour tokens the
//! kanban board reads (`craft_biz_ui::theme::set_tokens`). `GameCraft`'s default is
//! Baroque Velvet & Gold on the Baroque Damask backdrop with Ornate Double Border
//! frames. View > Interface Theme > Light goes to the skin's light partner
//! (Daylight Studio, or Archive Paper from Archive Paper Night), Dark goes back.
//!
//! The choice persists in `%LOCALAPPDATA%\gamecraft\skin.json`. Test states use an
//! empty app name, which never writes.

use crate::state::DesktopState;
use craft_biz_ui::skins::{self, BackdropStyle, CardDecorStyle, SkinId, SkinState};
use craft_biz_ui::theme;

/// Folder under `%LOCALAPPDATA%` that holds `GameCraft`'s `skin.json`.
const APP: &str = "gamecraft";

/// Backdrop repaint interval while an animated backdrop is on.
const BACKDROP_TICK: std::time::Duration = std::time::Duration::from_millis(120);

/// Baroque Velvet & Gold with its damask backdrop and ornate frames, saving
/// under `app` (empty: never saves).
#[must_use]
pub(crate) fn baroque(app: &str) -> SkinState {
    SkinState {
        skin: SkinId::BaroqueGold,
        decor: CardDecorStyle::OrnateDoubleBorder,
        last_dark: SkinId::BaroqueGold,
        backdrop: BackdropStyle::BaroqueDamask,
        app: app.to_string(),
        ..SkinState::default()
    }
}

/// The user's skin, or Baroque the first time (no `skin.json` yet).
#[must_use]
pub(crate) fn load() -> SkinState {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
    let file = std::path::Path::new(&base).join(APP).join("skin.json");
    if file.exists() {
        SkinState::load(APP)
    } else {
        baroque(APP)
    }
}

/// Install the suite fonts (the kanban's semibold family, `DejaVu` and emoji
/// fallbacks) once per context. Fonts take effect from the next frame, so this
/// returns false on the frame that installs them: skip drawing that frame.
pub(crate) fn ensure_fonts(ctx: &egui::Context) -> bool {
    let id = egui::Id::unique("gamecraft_suite_fonts");
    if ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
        return true;
    }
    theme::install_fonts(ctx);
    ctx.data_mut(|d| d.insert_temp(id, true));
    ctx.request_repaint();
    false
}

/// Apply a skin to the context: theme, visuals, readable weak text and the
/// suite tokens the kanban reads. Cheap enough to run every frame.
pub(crate) fn apply(ctx: &egui::Context, skin: &SkinState) {
    let palette = skin.palette();
    ctx.set_theme(if palette.is_light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
    skin.apply_to_ctx(ctx);
    // egui derives weak text by fading the main colour, which drops below
    // readable contrast on dark velvet; use the skin's own secondary text.
    ctx.all_styles_mut(|style| {
        style.visuals.weak_text_color = Some(palette.text_secondary);
    });
    theme::set_tokens(ctx, palette.tokens());
}

/// Paint the skin's backdrop over the whole of `ui`. Call first in a panel.
pub(crate) fn backdrop(skin: &SkinState, ui: &egui::Ui) {
    let palette = skin.palette();
    let animate = skin.animate_backdrop && skin.backdrop.animated();
    let time = if animate {
        // Seconds since start; wrapped so f32 keeps sub-frame precision.
        let secs = ui.input(|i| i.time) % 3600.0;
        // Below 3600, so the narrowing loses nothing that matters for a phase.
        #[allow(clippy::cast_possible_truncation)]
        let t = secs as f32;
        t
    } else {
        skins::FROZEN_BACKDROP_TIME
    };
    skins::paint_backdrop(
        ui,
        &palette,
        skin.backdrop,
        time,
        0.5,
        skin.backdrop_intensity,
    );
    if animate {
        ui.ctx().request_repaint_after(BACKDROP_TICK);
    }
}

/// Select a skin (the engine saves it).
pub(crate) fn select(state: &mut DesktopState, id: SkinId) {
    state.skin.select(id);
    after_change(state);
}

/// Dark or light: light goes to the skin's light partner, dark back to the last dark skin.
pub(crate) fn set_light(state: &mut DesktopState, light: bool) {
    if state.skin.palette().is_light != light {
        state.skin.toggle_daylight();
    }
    after_change(state);
}

/// Keep `state.light` in step with the skin and persist it.
fn after_change(state: &mut DesktopState) {
    state.light = state.skin.palette().is_light;
    state.skin.save();
    state.status = format!("skin: {}", state.skin.skin.label());
}

/// View > Skin submenu: every skin, then the settings window.
pub(crate) fn menu(state: &mut DesktopState, m: &mut egui::Ui) {
    for id in SkinId::ALL {
        if m.add(egui::Button::new(id.label()).selected(state.skin.skin == id))
            .clicked()
        {
            select(state, id);
            m.close();
        }
    }
    m.separator();
    if m.button("Skin Settings...").clicked() {
        state.skin_window = true;
        m.close();
    }
}

/// The skin settings window: skin, card frame, backdrop, intensity, animation.
pub(crate) fn window(state: &mut DesktopState, ctx: &egui::Context) {
    if !state.skin_window {
        return;
    }
    let before = serde_json::to_string(&state.skin).unwrap_or_default();
    let mut open = true;
    egui::Window::new("Skin")
        .open(&mut open)
        .resizable(false)
        .default_width(360.0)
        .show(ctx, |ui| {
            skins::skin_settings_card(ui, &mut state.skin);
        });
    state.skin_window = open;
    if serde_json::to_string(&state.skin).unwrap_or_default() != before {
        after_change(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn default_skin_is_baroque_with_damask_and_ornate_frames() {
        let skin = baroque("");
        assert_eq!(skin.skin, SkinId::BaroqueGold);
        assert_eq!(skin.backdrop, BackdropStyle::BaroqueDamask);
        assert_eq!(skin.decor, CardDecorStyle::OrnateDoubleBorder);
        assert!(!skin.palette().is_light);
    }

    #[test]
    fn apply_sets_visuals_and_board_tokens() {
        let ctx = egui::Context::default();
        let skin = baroque("");
        apply(&ctx, &skin);
        let p = skin.palette();
        assert_eq!(theme::current(&ctx).accent, p.accent_a);
        let visuals = ctx.global_style().visuals.clone();
        assert!(visuals.dark_mode);
        assert_eq!(visuals.panel_fill, p.canvas);
        assert_eq!(visuals.override_text_color, Some(p.text_primary));
    }

    #[test]
    fn light_and_dark_round_trip() {
        let mut state = DesktopState::from_text(
            "[gd_scene format=3]\n\n[node name=\"Root\" type=\"Node3D\"]\n",
            "uid://skin",
        );
        assert!(state.skin.app.is_empty(), "test state must never save");
        set_light(&mut state, true);
        assert!(state.light);
        assert!(state.skin.palette().is_light);
        set_light(&mut state, false);
        assert!(!state.light);
        assert_eq!(state.skin.skin, SkinId::BaroqueGold);
    }

    #[test]
    fn backdrop_paints_without_panicking() {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(400.0, 300.0))
            .build_ui(|ui| {
                let skin = baroque("");
                apply(ui.ctx(), &skin);
                backdrop(&skin, ui);
                ui.label("on velvet");
            });
        harness.run();
        assert!(harness.query_by_label("on velvet").is_some());
    }
}
