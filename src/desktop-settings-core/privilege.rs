//! Privileged writes for root-owned greeter configs through pkexec.
//!
//! The unprivileged process validates the draft, writes it to a private temp
//! file, and asks pkexec to run the hidden `dsctl privileged-apply` helper.
//! The helper accepts only the greetd and ReGreet config paths, verifies the
//! original bytes, validates the draft, backs up, and atomically replaces.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::fs::apply::ApplyOutcome;
use crate::fs::{atomic, backup, guard};
use desktop_settings_model::greetd::GreetdConfig;
use desktop_settings_model::regreet::RegreetConfig;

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
    std::env::var_os("DESKTOP_SETTINGS_PRIVILEGED_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/etc/greetd"))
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
    helper: &Path,
    component: PrivilegedComponent,
    target: &Path,
    original: &[u8],
    proposed: &[u8],
    overwrite: bool,
) -> Result<ApplyOutcome, String> {
    let dir = std::env::temp_dir();
    let base = format!("desktop-settings-{}-{}", std::process::id(), now_nonce());
    let original_path = dir.join(format!("{base}.original"));
    let proposed_path = dir.join(format!("{base}.proposed"));
    atomic::write(&original_path, original, 0o600).map_err(|error| error.to_string())?;
    if let Err(error) = atomic::write(&proposed_path, proposed, 0o600) {
        let _ = std::fs::remove_file(&original_path);
        return Err(error.to_string());
    }
    let status = Command::new("pkexec")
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
    let original_bytes = std::fs::read(original)
        .map_err(|error| format!("cannot read {}: {error}", original.display()))?;
    let proposed_bytes = std::fs::read(proposed)
        .map_err(|error| format!("cannot read {}: {error}", proposed.display()))?;
    if proposed_bytes.len() > 1024 * 1024 {
        return Err("proposed config is larger than 1 MiB".to_owned());
    }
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
    let _ = backup::create(&target).map_err(|error| error.to_string())?;
    atomic::write(&target, &proposed_bytes, 0o644).map_err(|error| error.to_string())?;
    println!("applied {}", target.display());
    Ok(())
}
