//! greetd typed values and lossless TOML reader/applier.

pub mod apply;
pub mod read;
pub mod values;

pub use read::GreetdConfig;
pub use values::{General, GreetdValues, Session, Terminal};
