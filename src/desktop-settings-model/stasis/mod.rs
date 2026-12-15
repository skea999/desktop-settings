//! Stasis typed values and lossless RUNE reader/applier.

pub mod apply;
pub mod read;
mod rune;
pub mod values;

pub use read::StasisConfig;
pub use values::{
    StasisAction, StasisDefaults, StasisPattern, StasisProfile, StasisValues, valid_action_name,
    valid_profile_name,
};
