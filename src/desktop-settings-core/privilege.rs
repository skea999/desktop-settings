//! Privileged writes for root-owned greeter configs through pkexec.
//!
//! The unprivileged process validates the draft, writes it to a private temp
//! file, and asks pkexec to run the installed helper copy of
//! `dsctl privileged-apply` at the fixed `/usr/libexec` path. The helper
//! accepts only the greetd and ReGreet config paths, verifies the original
//! bytes, validates the draft, backs up, and atomically replaces.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::fs::apply::ApplyOutcome;
use crate::fs::{atomic, backup, guard};
use desktop_settings_model::greetd::GreetdConfig;
use desktop_settings_model::regreet::RegreetConfig;

/// Fixed installed path of the privileged helper copy of `dsctl`.
pub const INSTALLED_HELPER_PATH: &str = "/usr/libexec/desktop-settings-privileged";

const INSTALL_HINT: &str = "install desktop-settings from its release package, or ask an administrator to complete the installation of the root-owned helper and polkit policy";

/// Fixed installed path of the privileged helper.
#[must_use]
pub fn helper_path() -> &'static Path {
    Path::new(INSTALLED_HELPER_PATH)
}

/// Validate the installed privileged helper before pkexec runs it.
pub fn validate_helper(path: &Path) -> Result<(), String> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| {
        format!(
            "privileged helper {} is missing or inaccessible: {error}; {INSTALL_HINT}",
            path.display()
        )
    })?;
    if metadata.file_type().is_symlink() {
        return Err(format!(
            "privileged helper {} must not be a symlink; {INSTALL_HINT}",
            path.display()
        ));
    }
    if !metadata.file_type().is_file() {
        return Err(format!(
            "privileged helper {} must be a regular file; {INSTALL_HINT}",
            path.display()
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let mode = metadata.mode();
        if mode & 0o111 == 0 {
            return Err(format!(
                "privileged helper {} is not executable; {INSTALL_HINT}",
                path.display()
            ));
        }
        if mode & 0o022 != 0 {
            return Err(format!(
                "privileged helper {} must not be group- or world-writable (mode {:o}); {INSTALL_HINT}",
                path.display(),
                mode & 0o777
            ));
        }
        if metadata.uid() != 0 {
            return Err(format!(
                "privileged helper {} must be owned by root (uid 0), not uid {}; {INSTALL_HINT}",
                path.display(),
                metadata.uid()
            ));
        }
    }
    Ok(())
}

/// Component accepted by the privileged helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivilegedComponent {
    Greetd,
    Regreet,
}

impl PrivilegedComponent {
    /// CLI name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Greetd => "greetd",
            Self::Regreet => "regreet",
        }
    }

    /// Parse a helper component name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "greetd" => Some(Self::Greetd),
            "regreet" => Some(Self::Regreet),
            _ => None,
        }
    }
}

fn allowed_root() -> PathBuf {
    PathBuf::from("/etc/greetd")
}

fn allowed_target(root: &Path, component: PrivilegedComponent) -> PathBuf {
    root.join(match component {
        PrivilegedComponent::Greetd => "config.toml",
        PrivilegedComponent::Regreet => "regreet.toml",
    })
}

/// Whether the process can create files in `directory`.
#[must_use]
pub fn directory_writable(directory: &Path) -> bool {
    let probe = directory.join(format!(".desktop-settings-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(probe);
            true
        }
        Err(_) => false,
    }
}

/// Parent side: apply a validated draft through pkexec.
pub fn apply_with_pkexec(
    component: PrivilegedComponent,
    target: &Path,
    original: &[u8],
    proposed: &[u8],
    overwrite: bool,
) -> Result<ApplyOutcome, String> {
    let helper = helper_path();
    validate_helper(helper)?;
    let dir = std::env::temp_dir();
    let base = format!("desktop-settings-{}-{}", std::process::id(), now_nonce());
    let original_path = dir.join(format!("{base}.original"));
    let proposed_path = dir.join(format!("{base}.proposed"));
    atomic::write(&original_path, original, 0o600).map_err(|error| error.to_string())?;
    if let Err(error) = atomic::write(&proposed_path, proposed, 0o600) {
        let _ = std::fs::remove_file(&original_path);
        return Err(error.to_string());
    }
    let status = Command::new("/usr/bin/pkexec")
        .arg(helper)
        .arg("privileged-apply")
        .arg("--component")
        .arg(component.name())
        .arg("--target")
        .arg(target)
        .arg("--original")
        .arg(&original_path)
        .arg("--proposed")
        .arg(&proposed_path)
        .args(overwrite.then_some("--overwrite"))
        .status()
        .map_err(|error| format!("cannot run pkexec: {error}"));
    let _ = std::fs::remove_file(&original_path);
    let _ = std::fs::remove_file(&proposed_path);
    let status = status?;
    if !status.success() {
        return Err(format!("privileged apply failed with {status}"));
    }
    Ok(ApplyOutcome {
        target: target.to_path_buf(),
        backup: None,
        written: proposed.len(),
    })
}

fn now_nonce() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos())
}

/// Helper side: verify, validate, back up, and atomically write.
pub fn privileged_apply(
    component: PrivilegedComponent,
    target: &Path,
    original: &Path,
    proposed: &Path,
    overwrite: bool,
) -> Result<(), String> {
    privileged_apply_in(
        &allowed_root(),
        component,
        target,
        original,
        proposed,
        overwrite,
    )
}

/// Testable helper with an explicit allowed root.
#[doc(hidden)]
pub fn privileged_apply_in(
    root: &Path,
    component: PrivilegedComponent,
    target: &Path,
    original: &Path,
    proposed: &Path,
    overwrite: bool,
) -> Result<(), String> {
    let expected_target = allowed_target(root, component);
    let target = guard::resolve_target(target).map_err(|error| error.to_string())?;
    if target != expected_target {
        return Err(format!(
            "refusing privileged write outside {}",
            expected_target.display()
        ));
    }
    let original_bytes = read_private_file(original)?;
    let proposed_bytes = read_private_file(proposed)?;
    let current = guard::read(&target).map_err(|error| error.to_string())?;
    if !overwrite && current != original_bytes {
        return Err("configuration changed on disk; reload and retry".to_owned());
    }
    let text = String::from_utf8(proposed_bytes.clone())
        .map_err(|error| format!("proposed config is not UTF-8: {error}"))?;
    match component {
        PrivilegedComponent::Greetd => {
            GreetdConfig::parse(text).map_err(|error| error.to_string())?;
        }
        PrivilegedComponent::Regreet => {
            RegreetConfig::parse(text).map_err(|error| error.to_string())?;
        }
    }
    let default_mode = match component {
        PrivilegedComponent::Greetd => 0o644,
        PrivilegedComponent::Regreet => 0o600,
    };
    let _ = backup::create(&target).map_err(|error| error.to_string())?;
    atomic::write(&target, &proposed_bytes, default_mode).map_err(|error| error.to_string())?;
    println!("applied {}", target.display());
    Ok(())
}

fn read_private_file(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?;
    if !metadata.file_type().is_file() {
        return Err(format!("{} is not a regular file", path.display()));
    }
    if metadata.len() > 1024 * 1024 {
        return Err(format!("{} is larger than 1 MiB", path.display()));
    }
    #[cfg(unix)]
    if let Ok(uid) = std::env::var("PKEXEC_UID")
        && let Ok(uid) = uid.parse::<u32>()
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.uid() != uid {
            return Err(format!("{} is not owned by the caller", path.display()));
        }
    }
    let file = std::fs::File::open(path)
        .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if bytes.len() > 1024 * 1024 {
        return Err(format!("{} is larger than 1 MiB", path.display()));
    }
    Ok(bytes)
}
