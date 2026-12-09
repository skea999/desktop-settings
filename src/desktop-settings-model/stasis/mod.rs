//! Stasis typed values and lossless RUNE reader/applier.

pub mod apply;
pub mod read;
pub mod values;

pub use read::StasisConfig;
pub use values::{StasisDefaults, StasisValues};
