//! ReGreet typed values and lossless TOML reader/applier.

pub mod apply;
pub mod read;
pub mod values;

pub use read::RegreetConfig;
pub use values::{Appearance, Background, Clock, Commands, Gtk, RegreetValues, Widget};
