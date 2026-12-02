//! Skins: `DevCraft`'s skin engine (`vendor::skins`) wired into the shell.
//!
//! The skin owns the egui visuals, the backdrop painted behind the library and
//! the board, the frame drawn around each game card and the colour tokens the
//! kanban board reads. The default is Baroque Velvet & Gold on the Baroque Damask
//! backdrop with Ornate Double Border frames. Daylight Studio is the light skin,
//! so View > Interface Theme > Light switches to it and Dark switches back.
//!
//! The choice persists in `%LOCALAPPDATA%\gamecraft\skin.json`.

use crate::state::DesktopState;
use crate::vendor::biz_theme::{self, Tokens};
use crate::vendor::skins::{self, SkinId, SkinPalette, SkinState};

/// Backdrop repaint interval while an animated backdrop is on.
const BACKDROP_TICK: std::time::Duration = std::time::Duration::from_millis(120);

/// Apply a skin to the context: theme, visuals, readable weak text and the
/// kanban tokens. Cheap enough to run every frame (`DevCraft` does).
pub(crate) fn apply(ctx: &egui::Context, skin: &SkinState) {
    let palette = skin.palette();
    ctx.set_theme(if palette.is_light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
    skin.apply_to_ctx(ctx);
    // egui derives weak text by fading the main colour, which drops below
    // readable contrast on the dark velvet; use the skin's own secondary text.
    ctx.all_styles_mut(|style| {
        style.visuals.weak_text_color = Some(palette.text_secondary);
    });
    biz_theme::set_skin_tokens(ctx, tokens(&palette));
}

/// Blend two colours, `t` = share of `b`.
fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let lerp = |x: u8, y: u8| -> u8 {
        let v = f32::from(x) + (f32::from(y) - f32::from(x)) * t;
        // Clamped to the u8 range first, so the cast cannot truncate or wrap.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let out = v.round().clamp(0.0, 255.0) as u8;
        out
    };
    egui::Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

/// Kanban colour tokens derived from a skin palette.
#[must_use]
pub(crate) fn tokens(p: &SkinPalette) -> Tokens {
    let dark = !p.is_light;
    Tokens {
        dark,
        canvas: p.canvas,
        surface: p.card_fill,
        sunken: p.chassis,
        text: p.text_primary,
        text_weak: p.text_secondary,
        border: p.card_border.gamma_multiply(0.55),
        border_strong: p.accent_a,
        accent: p.accent_a,
        on_accent: if dark {
            egui::Color32::from_rgb(16, 10, 6)
        } else {
            egui::Color32::WHITE
        },
        accent_soft: mix(p.card_fill, p.accent_a, 0.22),
        shadow: egui::Color32::from_black_alpha(if dark { 150 } else { 50 }),
    }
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

/// Select a skin and remember it.
pub(crate) fn select(state: &mut DesktopState, id: SkinId) {
    state.skin.select(id);
    after_change(state);
}

/// Dark or light: Daylight Studio is the light skin; dark returns to the last dark one.
pub(crate) fn set_light(state: &mut DesktopState, light: bool) {
    if state.skin.palette().is_light != light {
        state.skin.toggle_daylight();
    }
    after_change(state);
}

/// Keep `state.light` in step with the skin and persist it (tests never write).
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
    use crate::vendor::skins::{BackdropStyle, CardDecorStyle};
    use egui_kittest::kittest::Queryable;

    #[test]
    fn default_skin_is_baroque_with_damask_and_ornate_frames() {
        let skin = SkinState::default();
        assert_eq!(skin.skin, SkinId::BaroqueGold);
        assert_eq!(skin.backdrop, BackdropStyle::BaroqueDamask);
        assert_eq!(skin.decor, CardDecorStyle::OrnateDoubleBorder);
        assert!(!skin.palette().is_light);
    }

    #[test]
    fn tokens_follow_the_palette() {
        let p = SkinState::default().palette();
        let t = tokens(&p);
        assert!(t.dark);
        assert_eq!(t.surface, p.card_fill);
        assert_eq!(t.accent, p.accent_a);
        assert_eq!(t.text, p.text_primary);
        // The soft accent sits between the card fill and the gold.
        assert_ne!(t.accent_soft, p.card_fill);
        assert_ne!(t.accent_soft, p.accent_a);
    }

    #[test]
    fn apply_sets_visuals_and_board_tokens() {
        let ctx = egui::Context::default();
        let skin = SkinState::default();
        apply(&ctx, &skin);
        let p = skin.palette();
        assert_eq!(biz_theme::current(&ctx).accent, p.accent_a);
        let visuals = ctx.global_style().visuals.clone();
        assert!(visuals.dark_mode);
        assert_eq!(visuals.panel_fill, p.canvas);
        assert_eq!(visuals.override_text_color, Some(p.text_primary));
    }

    #[test]
    fn light_and_dark_round_trip_through_daylight() {
        let mut state = DesktopState::from_text(
            "[gd_scene format=3]\n\n[node name=\"Root\" type=\"Node3D\"]\n",
            "uid://skin",
        );
        set_light(&mut state, true);
        assert!(state.light);
        assert_eq!(state.skin.skin, SkinId::DaylightStudio);
        set_light(&mut state, false);
        assert!(!state.light);
        assert_eq!(state.skin.skin, SkinId::BaroqueGold);
    }

    #[test]
    fn backdrop_paints_without_panicking() {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(400.0, 300.0))
            .build_ui(|ui| {
                let skin = SkinState::default();
                apply(ui.ctx(), &skin);
                backdrop(&skin, ui);
                ui.label("on velvet");
            });
        harness.run();
        assert!(harness.query_by_label("on velvet").is_some());
    }
}
