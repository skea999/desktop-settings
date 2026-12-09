//! Shared temporary-directory helpers for integration tests.

use std::fs;
use std::path::{Path, PathBuf};

/// Create a clean directory under Cargo's target temp root.
pub fn case_dir(namespace: &str, name: &str) -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(namespace)
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create case directory");
    directory
}

/// Unix permission bits for a path.
#[cfg(unix)]
#[allow(dead_code)]
pub fn file_mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .expect("file metadata")
        .permissions()
        .mode()
        & 0o777
}
