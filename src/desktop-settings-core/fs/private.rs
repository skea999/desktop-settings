//! Private staging helpers for privileged uploads and validator configs.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Create a new directory that only the current user can enter.
pub(crate) fn create_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir(path)
    }
}

/// Create a new file with mode 0600, refusing to replace an existing path.
pub(crate) fn write_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut file = create_file(path)?;
    file.write_all(contents)?;
    file.sync_all()
}

/// Write an ephemeral validation draft without paying for fsync.
pub(crate) fn write_file_unsynced(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut file = create_file(path)?;
    file.write_all(contents)
}

fn create_file(path: &Path) -> io::Result<std::fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}
