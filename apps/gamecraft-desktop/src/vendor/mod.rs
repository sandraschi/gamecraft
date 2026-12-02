//! Code vendored from Sandra's other craft repos, kept close to its source so it can
//! be re-synced by hand (each file names its origin and commit).
//!
//! The sources are written against plainer lints than GameCraft's pedantic set
//! (`as` casts in pixel maths, long painting functions, undocumented helpers).
//! Rewriting them to satisfy pedantic clippy would fork them for no behaviour
//! gain, so the pedantic and doc lints are relaxed for this module only. The
//! safety lints stay: no unsafe, no unwrap, no expect, no panic.
#![allow(
    clippy::pedantic,
    missing_docs,
    dead_code,
    clippy::too_many_lines,
    clippy::too_many_arguments
)]

pub(crate) mod biz_theme;
pub(crate) mod biz_widgets;
pub(crate) mod kanban;
pub(crate) mod skins;
