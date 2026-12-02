//! Vendored from sandraschi/craft-biz (crates/craft-biz-ui/src/theme.rs @ 18ed77d),
//! trimmed to what the kanban board uses. Changes: `current` returns tokens
//! derived from the active GameCraft skin when one is set, and `semibold` maps to
//! the proportional face (GameCraft does not install craft-biz's DejaVu fonts).
//! Re-sync by hand; craft-biz-ui is not a dependency because its `egui_gantt`
//! path dependency does not resolve outside the craft-biz checkout.
use egui::{Color32, Context, FontFamily};

/// Semantic colour role for pills, card accents, toasts and charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Info,
    Ok,
    Warn,
    Danger,
    Violet,
    Teal,
}

impl Tone {
    pub const ALL: [Tone; 8] = [
        Tone::Neutral,
        Tone::Accent,
        Tone::Info,
        Tone::Ok,
        Tone::Warn,
        Tone::Danger,
        Tone::Violet,
        Tone::Teal,
    ];
}

/// Every colour the kit paints with. Derived from the current dark/light mode.
#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    pub dark: bool,
    /// Window background behind panels.
    pub canvas: Color32,
    /// Panels, cards, table rows.
    pub surface: Color32,
    /// Slightly raised areas: column backgrounds, table header, stripes.
    pub sunken: Color32,
    pub text: Color32,
    /// Secondary text. Still >= 7:1 on `surface`.
    pub text_weak: Color32,
    /// Hairlines between rows, card edges.
    pub border: Color32,
    /// Input and focus borders (>= 3:1 non-text contrast).
    pub border_strong: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub accent_soft: Color32,
    pub shadow: Color32,
}

pub fn tokens(dark: bool) -> Tokens {
    if dark {
        Tokens {
            dark,
            canvas: Color32::from_rgb(0x0B, 0x10, 0x17),
            surface: Color32::from_rgb(0x15, 0x1B, 0x25),
            sunken: Color32::from_rgb(0x1C, 0x24, 0x31),
            text: Color32::from_rgb(0xF3, 0xF6, 0xFA),
            text_weak: Color32::from_rgb(0xC6, 0xCE, 0xD9),
            border: Color32::from_rgb(0x33, 0x3D, 0x4C),
            border_strong: Color32::from_rgb(0x6A, 0x78, 0x8C),
            accent: Color32::from_rgb(0x74, 0xA7, 0xFF),
            on_accent: Color32::from_rgb(0x07, 0x14, 0x2B),
            accent_soft: Color32::from_rgb(0x1B, 0x33, 0x5C),
            shadow: Color32::from_black_alpha(140),
        }
    } else {
        Tokens {
            dark,
            canvas: Color32::from_rgb(0xEE, 0xF1, 0xF5),
            surface: Color32::WHITE,
            sunken: Color32::from_rgb(0xF4, 0xF6, 0xF9),
            text: Color32::from_rgb(0x0B, 0x12, 0x20),
            text_weak: Color32::from_rgb(0x36, 0x41, 0x52),
            border: Color32::from_rgb(0xC9, 0xD1, 0xDC),
            border_strong: Color32::from_rgb(0x6B, 0x76, 0x86),
            accent: Color32::from_rgb(0x1A, 0x55, 0xD6),
            on_accent: Color32::WHITE,
            accent_soft: Color32::from_rgb(0xDC, 0xE7, 0xFD),
            shadow: Color32::from_black_alpha(38),
        }
    }
}

/// Id under which the active skin stores its tokens in the context.
fn skin_tokens_id() -> egui::Id {
    egui::Id::unique("gamecraft_skin_tokens")
}

/// Publish the active skin's tokens; [`current`] returns them from then on.
pub fn set_skin_tokens(ctx: &Context, tokens: Tokens) {
    ctx.data_mut(|d| d.insert_temp(skin_tokens_id(), tokens));
}

/// Current tokens for a context: the active skin's, else the plain dark/light set.
pub fn current(ctx: &Context) -> Tokens {
    ctx.data(|d| d.get_temp::<Tokens>(skin_tokens_id()))
        .unwrap_or_else(|| tokens(ctx.global_style().visuals.dark_mode))
}

/// (foreground, background) of a tone. Foreground on background is >= 7:1.
pub fn tone_colors(tone: Tone, dark: bool) -> (Color32, Color32) {
    let c = |r, g, b| Color32::from_rgb(r, g, b);
    if dark {
        match tone {
            Tone::Neutral => (c(0xDD, 0xE3, 0xEC), c(0x2A, 0x33, 0x42)),
            Tone::Accent => (c(0xB7, 0xD0, 0xFF), c(0x1B, 0x33, 0x5C)),
            Tone::Info => (c(0xA6, 0xE1, 0xFF), c(0x10, 0x34, 0x4A)),
            Tone::Ok => (c(0x95, 0xEB, 0xB6), c(0x10, 0x36, 0x21)),
            Tone::Warn => (c(0xFF, 0xD5, 0x8F), c(0x3D, 0x2B, 0x0B)),
            Tone::Danger => (c(0xFF, 0xAC, 0xAC), c(0x43, 0x16, 0x16)),
            Tone::Violet => (c(0xD4, 0xBF, 0xFF), c(0x2E, 0x1F, 0x50)),
            Tone::Teal => (c(0x8F, 0xEB, 0xDF), c(0x0E, 0x36, 0x33)),
        }
    } else {
        match tone {
            Tone::Neutral => (c(0x1F, 0x29, 0x37), c(0xE4, 0xE9, 0xF0)),
            Tone::Accent => (c(0x0E, 0x3A, 0x9C), c(0xDC, 0xE7, 0xFD)),
            Tone::Info => (c(0x07, 0x4A, 0x6E), c(0xD6, 0xF0, 0xFC)),
            Tone::Ok => (c(0x0B, 0x55, 0x2A), c(0xD4, 0xF3, 0xE0)),
            Tone::Warn => (c(0x6E, 0x3A, 0x00), c(0xFD, 0xE8, 0xC4)),
            Tone::Danger => (c(0x8A, 0x10, 0x10), c(0xFB, 0xDB, 0xDB)),
            Tone::Violet => (c(0x45, 0x1A, 0x8F), c(0xEA, 0xE0, 0xFD)),
            Tone::Teal => (c(0x0A, 0x4D, 0x47), c(0xD2, 0xF4, 0xEF)),
        }
    }
}

/// A saturated colour for accent bars, chart lines and avatars (white or dark text readable on it).
pub fn tone_solid(tone: Tone, dark: bool) -> Color32 {
    let c = |r, g, b| Color32::from_rgb(r, g, b);
    match (tone, dark) {
        (Tone::Neutral, false) => c(0x5B, 0x67, 0x78),
        (Tone::Neutral, true) => c(0x8D, 0x99, 0xAB),
        (Tone::Accent, false) => c(0x1A, 0x55, 0xD6),
        (Tone::Accent, true) => c(0x74, 0xA7, 0xFF),
        (Tone::Info, false) => c(0x08, 0x7C, 0xB4),
        (Tone::Info, true) => c(0x4F, 0xC3, 0xF7),
        (Tone::Ok, false) => c(0x15, 0x80, 0x3D),
        (Tone::Ok, true) => c(0x4A, 0xDE, 0x80),
        (Tone::Warn, false) => c(0xC2, 0x6A, 0x00),
        (Tone::Warn, true) => c(0xFB, 0xBF, 0x24),
        (Tone::Danger, false) => c(0xC6, 0x22, 0x22),
        (Tone::Danger, true) => c(0xF8, 0x71, 0x71),
        (Tone::Violet, false) => c(0x6D, 0x28, 0xD9),
        (Tone::Violet, true) => c(0xA7, 0x8B, 0xFA),
        (Tone::Teal, false) => c(0x0F, 0x76, 0x6E),
        (Tone::Teal, true) => c(0x2D, 0xD4, 0xBF),
    }
}

/// The craft-biz semibold face; GameCraft draws it with the proportional font.
pub fn semibold() -> FontFamily {
    FontFamily::Proportional
}
