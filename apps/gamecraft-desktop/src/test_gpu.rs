//! The GPU device for rendering tests (snapshots, viewport, doc shots).
//!
//! `egui_kittest` prefers a CPU adapter. On Windows that is `WARP`, which runs on
//! DX12, and on Goliath its test device comes up lost (`Device(Lost)`). So the
//! tests leave DX12 out and land on Vulkan (or Metal, or GL) unless
//! `WGPU_BACKEND` names a backend, which then wins as usual.

use eframe::egui_wgpu::{wgpu, WgpuSetup};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// One GPU test at a time: several test threads creating Vulkan devices at
/// once intermittently hung a run on Goliath.
static GPU: Mutex<()> = Mutex::new(());

/// Hold this for the whole of a GPU test.
pub(crate) fn serial() -> MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Kittest's default setup without DX12, unless `WGPU_BACKEND` is set.
#[must_use]
pub(crate) fn setup() -> WgpuSetup {
    let mut setup = egui_kittest::wgpu::default_wgpu_setup();
    if std::env::var_os("WGPU_BACKEND").is_none() {
        if let WgpuSetup::CreateNew(create) = &mut setup {
            create
                .instance_descriptor
                .backends
                .remove(wgpu::Backends::DX12);
        }
    }
    setup
}
