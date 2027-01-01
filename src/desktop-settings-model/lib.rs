#![forbid(unsafe_code)]
//! Hand-written typed ashell and Niri models with lossless readers/appliers.

pub mod ashell;
pub mod error;
pub mod greetd;
mod lines;
pub mod log_notify;
pub mod mimeapps;
pub mod niri;
pub mod raffi;
pub mod regreet;
pub mod stasis;
mod toml;
pub mod veila;

pub use error::Error;
pub use toml::TomlRenderCache;
