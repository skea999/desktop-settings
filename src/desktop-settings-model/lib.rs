#![forbid(unsafe_code)]
//! Hand-written typed ashell and Niri models with lossless readers/appliers.

pub mod ashell;
pub mod error;
pub mod greetd;
pub mod niri;
pub mod regreet;
mod toml;
pub mod veila;

pub use error::Error;
