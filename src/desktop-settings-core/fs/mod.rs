//! Filesystem safety: backups, atomic replace, conflict guards, apply.

pub mod apply;
pub mod atomic;
pub mod backup;
pub mod guard;
pub(crate) mod private;
