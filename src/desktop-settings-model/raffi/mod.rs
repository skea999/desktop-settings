//! Raffi typed values and lossless YAML reader/applier.

pub mod addons;
pub mod apply;
pub mod read;
pub mod values;
pub mod websearch;
pub mod yaml;

pub use read::RaffiConfig;
pub use values::{Preview, PreviewColors, RaffiGeneral, RaffiValues, ThemeColors};
pub use websearch::WebSearch;
