//! Vendored from sandraschi/craft-biz (crates/craft-biz-ui/src/widgets.rs @ 18ed77d),
//! trimmed to the pills and avatars the kanban board paints.
use super::biz_theme::{self as theme, semibold, Tone};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

/// Rounded label with tone colours. Returns the response (hover for tooltips).
pub fn pill(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    let dark = ui.visuals().dark_mode;
    let (fg, bg) = theme::tone_colors(tone, dark);
    let font = FontId::new(12.5, semibold());
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let size = galley.size() + egui::vec2(16.0, 6.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, CornerRadius::same(255), bg);
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, fg);
    }
    resp
}

/// Paint a pill at a position (for custom-painted widgets like kanban cards). Returns its width.
pub fn paint_pill(
    painter: &egui::Painter,
    left_top: Pos2,
    text: &str,
    tone: Tone,
    dark: bool,
) -> Rect {
    let (fg, bg) = theme::tone_colors(tone, dark);
    let galley = painter.layout_no_wrap(text.to_string(), FontId::new(12.0, semibold()), fg);
    let rect = Rect::from_min_size(left_top, galley.size() + egui::vec2(14.0, 5.0));
    painter.rect_filled(rect, CornerRadius::same(255), bg);
    painter.galley(rect.center() - galley.size() / 2.0, galley, fg);
    rect
}

/// Size a pill would take, for layout before painting.
pub fn pill_size(painter: &egui::Painter, text: &str) -> Vec2 {
    painter
        .layout_no_wrap(
            text.to_string(),
            FontId::new(12.0, semibold()),
            Color32::WHITE,
        )
        .size()
        + egui::vec2(14.0, 5.0)
}

const AVATAR_TONES: [Tone; 6] = [
    Tone::Accent,
    Tone::Violet,
    Tone::Teal,
    Tone::Ok,
    Tone::Warn,
    Tone::Info,
];

/// Stable colour for a name.
pub fn avatar_tone(name: &str) -> Tone {
    let h = name
        .bytes()
        .fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    AVATAR_TONES[(h as usize) % AVATAR_TONES.len()]
}

pub fn initials(name: &str) -> String {
    let parts: Vec<&str> = name
        .split(|c: char| c.is_whitespace() || c == '.' || c == '@')
        .filter(|p| !p.is_empty())
        .collect();
    let mut s: String = parts
        .iter()
        .take(2)
        .filter_map(|p| p.chars().next())
        .collect();
    if s.is_empty() {
        s.push('?');
    }
    s.to_uppercase()
}

/// Paint a round avatar with initials.
pub fn paint_avatar(painter: &egui::Painter, center: Pos2, radius: f32, name: &str, dark: bool) {
    let (fg, bg) = theme::tone_colors(avatar_tone(name), dark);
    painter.circle_filled(center, radius, bg);
    painter.circle_stroke(center, radius, Stroke::new(1.0, fg.gamma_multiply(0.4)));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        initials(name),
        FontId::new(radius * 0.9, semibold()),
        fg,
    );
}
