//! Veila typed values and lossless TOML reader/applier.

pub mod apply;
pub mod read;
pub mod values;

pub use read::VeilaConfig;
pub use values::{Battery, Fingerprint, Idle, Lock, VeilaValues, Weather};
