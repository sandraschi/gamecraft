//! Uhrwerk as a place in Overte.
//!
//! The rules (`gamecraft_sim::clockwork`) run in this process. The Overte domain holds one
//! invisible entity whose script loads the scene from here; each visitor's client draws it
//! with local entities and sends clicks back. See `docs/OVERTE.md`.

pub mod glb;
pub mod scene;
pub mod server;
pub mod session;
mod sky;
