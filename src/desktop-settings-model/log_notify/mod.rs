//! log-notify typed values and lossless TOML reader/applier.

pub mod apply;
pub mod read;
pub mod values;

pub use read::LogNotifyConfig;
pub use values::{General, LogNotifyValues, Source, Urgency};
