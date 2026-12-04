#![forbid(unsafe_code)]
//! Hand-written typed ashell and Niri models with lossless readers/appliers.

pub mod ashell;
pub mod error;
pub mod niri;

pub use error::Error;
