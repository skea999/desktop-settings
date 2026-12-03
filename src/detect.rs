//! Component discovery. A section is available only when its binary is on
//! `PATH`; config-file existence is deliberately ignored.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

/// A configurable component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Component {
    Ashell,
    Niri,
}

impl Component {
    pub const ALL: [Self; 2] = [Self::Ashell, Self::Niri];

    #[must_use]
    pub const fn binary(self) -> &'static str {
        match self {
            Self::Ashell => "ashell",
            Self::Niri => "niri",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ashell => "Ashell",
            Self::Niri => "Niri",
        }
    }
}

/// Resolved binaries for this process.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detection {
    pub ashell: Option<PathBuf>,
    pub niri: Option<PathBuf>,
}

impl Detection {
    #[must_use]
    pub fn detect() -> Self {
        let path = env::var_os("PATH").unwrap_or_default();
        Self::from_path_var(path.as_os_str())
    }

    #[must_use]
    pub fn from_path_var(path: &OsStr) -> Self {
        Self {
            ashell: find_in_path(Component::Ashell, path),
            niri: find_in_path(Component::Niri, path),
        }
    }

    #[must_use]
    pub fn is_available(&self, component: Component) -> bool {
        self.binary(component).is_some()
    }

    #[must_use]
    pub fn binary(&self, component: Component) -> Option<&Path> {
        match component {
            Component::Ashell => self.ashell.as_deref(),
            Component::Niri => self.niri.as_deref(),
        }
    }
}

/// Find one executable in a `PATH` value.
#[must_use]
pub fn find_in_path(component: Component, path: &OsStr) -> Option<PathBuf> {
    env::split_paths(path)
        .map(|directory| directory.join(component.binary()))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }

    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn fixture_dir(name: &str) -> PathBuf {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("artifacts/tests/detect")
            .join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture dir");
        root
    }

    fn write_executable(path: &Path) {
        let mut file = fs::File::create(path).expect("create fixture binary");
        file.write_all(b"#!/bin/sh\nexit 0\n")
            .expect("write fixture binary");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755))
                .expect("mark fixture executable");
        }
    }

    #[test]
    fn missing_binaries_are_not_detected() {
        let dir = fixture_dir("missing");
        let detection = Detection::from_path_var(dir.as_os_str());

        assert!(!detection.is_available(Component::Ashell));
        assert!(!detection.is_available(Component::Niri));

        fs::remove_dir_all(dir).expect("clean fixture");
    }

    #[test]
    fn executable_binaries_are_detected() {
        let dir = fixture_dir("present");
        write_executable(&dir.join("ashell"));
        write_executable(&dir.join("niri"));

        let detection = Detection::from_path_var(dir.as_os_str());

        assert_eq!(
            detection.binary(Component::Ashell),
            Some(dir.join("ashell").as_path())
        );
        assert_eq!(
            detection.binary(Component::Niri),
            Some(dir.join("niri").as_path())
        );

        fs::remove_dir_all(dir).expect("clean fixture");
    }

    #[test]
    fn non_executable_file_is_ignored() {
        let dir = fixture_dir("mode");
        fs::write(dir.join("ashell"), b"not executable").expect("write file");

        assert!(!Detection::from_path_var(dir.as_os_str()).is_available(Component::Ashell));

        fs::remove_dir_all(dir).expect("clean fixture");
    }
}
