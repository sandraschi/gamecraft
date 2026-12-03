//! Screenshots for the docs, rendered offscreen from the real shell frame over the
//! real depot (library, board, editor) into `docs/screenshots/`.
//!
//! Ignored by default because it writes files and needs a GPU test device:
//!
//! ```text
//! cargo test -p gamecraft-desktop docshots -- --ignored
//! ```
//!
//! The device comes from `test_gpu` (no DX12, whose WARP test device is lost on Goliath).

use crate::state::DesktopState;
use std::path::PathBuf;

/// Window size of every shot.
const SIZE: egui::Vec2 = egui::vec2(1500.0, 900.0);
/// Frames run before a shot, so panels settle and thumbnails upload.
const SETTLE: usize = 6;

/// Repo root, from this crate's location.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Shell state over the real depot with the platformer scene loaded.
fn state() -> DesktopState {
    let scene = root().join("depot/games/platformer/main.tscn");
    let text = std::fs::read_to_string(&scene).unwrap_or_default();
    let mut state = DesktopState::from_text(text.as_str(), "uid://docshots");
    state.scene_path = Some(scene);
    // Recording requests a repaint every frame; shots want a still frame.
    state.recording = false;
    // Third game in the visible order, so the detail card has something to show.
    state.step_selection(0);
    state.step_selection(1);
    state.step_selection(1);
    state
}

/// Render the shell in `mode` and write `docs/screenshots/<name>.png`.
fn shot(name: &str, mode: crate::menu::Action) {
    let _gpu = crate::test_gpu::serial();
    let mut harness = egui_kittest::Harness::builder()
        .wgpu_setup(crate::test_gpu::setup())
        .with_size(SIZE)
        .build_ui_state(|ui, state: &mut DesktopState| state.frame(ui), state());
    let ctx = harness.ctx.clone();
    {
        let state = harness.state_mut();
        state.thumbs = crate::state::load_thumbs(&ctx, state.depot_games.as_slice());
        crate::menu::run(state, mode, &ctx);
    }
    harness.run_steps(SETTLE);
    let image = match harness.render() {
        Ok(image) => image,
        Err(err) => {
            assert!(err.is_empty(), "render failed: {err}");
            return;
        }
    };
    // The harness leaves a transparent margin around the window; keep only what was drawn.
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, px) in image.enumerate_pixels() {
        if px.0[3] == 255 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    assert!(x1 >= x0 && y1 >= y0, "{name}: nothing was drawn");
    let image = image::imageops::crop_imm(&image, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    let path = root().join("docs/screenshots").join(format!("{name}.png"));
    let saved = image.save(&path);
    assert!(saved.is_ok(), "cannot write {}: {saved:?}", path.display());
}

#[test]
#[ignore = "writes docs/screenshots and needs a GPU test device"]
fn docshots_library_board_editor() {
    use crate::menu::Action;
    shot("desktop-library", Action::ShowLibrary);
    shot("desktop-board", Action::ShowBoard);
    shot("desktop-editor", Action::ShowEditor);
}
