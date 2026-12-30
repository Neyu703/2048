//! 2048 in Rust. Everything except [`web`] is plain, host-testable Rust; `web` binds it to the browser.

pub mod anim;
pub mod app;
pub mod game;
pub mod glyphs;
pub mod layout;
pub mod meter;
pub mod playout;
pub mod save;
pub mod scene;
pub mod session;
pub mod solver;
pub mod theme;
#[cfg(target_arch = "wasm32")]
mod web;
