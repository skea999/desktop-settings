//! Privileged writes for root-owned greeter configs through pkexec.
//!
//! The unprivileged process validates the draft, writes it to a private temp
//! directory, and asks pkexec to run the installed helper copy of
//! `dsctl privileged-apply` at the fixed `/usr/libexec` path. The helper
//! accepts only the greetd and ReGreet config paths, verifies the original
//! bytes, validates the draft, backs up, and atomically replaces.

use std::ffi::{OsStr, OsString};
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::fs::apply::ApplyOutcome;
use crate::fs::guard::{self, MAX_CONFIG_BYTES};
use crate::fs::private;
use crate::fs::{atomic, backup};
use crate::subprocess::{self, Limits, SubprocessError};
use desktop_settings_model::greetd::GreetdConfig;
use desktop_settings_model::regreet::RegreetConfig;

/// Fixed installed path of the privileged helper copy of `dsctl`.
pub const INSTALLED_HELPER_PATH: &str = "/usr/libexec/desktop-settings-privileged";

/// File name of the installed privileged helper binary.
pub const HELPER_FILE_NAME: &str = "desktop-settings-privileged";

const INSTALL_HINT: &str = "install desktop-settings from its release package, or ask an administrator to complete the installation of the root-owned helper and polkit policy";

static UPLOAD_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Fixed installed path of the privileged helper.
#[must_use]
pub fn helper_path() -> &'static Path {
    Path::new(INSTALLED_HELPER_PATH)
}

/// Whether `current_exe` identifies the installed privileged helper copy.
///
/// Detection uses the running executable path and its canonical path, never
/// only `argv[0]`, so renaming commands cannot bypass the helper argument
/// allowlist.
#[must_use]
pub fn is_helper_invocation(current_exe: &Path) -> bool {
    current_exe == helper_path() || current_exe.file_name() == Some(OsStr::new(HELPER_FILE_NAME))
}

/// Allow only the exact `privileged-apply` command shape from the installed
/// helper copy. Every other subcommand, flag, or extra argument is rejected.
pub fn helper_args_allowed<I, S>(args: I) -> Result<(), String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let args: Vec<OsString> = args
        .into_iter()
        .map(|arg| arg.as_ref().to_os_string())
        .collect();
    let fail = || "privileged helper only accepts the exact privileged-apply command".to_owned();
    let expected_len = if args.len() == 10 && args[9] == "--overwrite" {
        10
    } else {
        9
    };
    if args.len() != expected_len {
        return Err(fail());
    }
    if args[0] != "privileged-apply"
        || args[1] != "--component"
        || args[3] != "--target"
        || args[5] != "--original"
        || args[7] != "--proposed"
    {
        return Err(fail());
    }
    if args[2] != "greetd" && args[2] != "regreet" && args[2] != "settings" {
        return Err(fail());
    }
    for index in [4, 6, 8] {
        if args[index].is_empty()
            || args[index]
                .to_str()
                .is_some_and(|value| value.starts_with('-'))
        {
            return Err(fail());
        }
    }
    Ok(())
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
        validate_helper_file_mode(path, &metadata)?;
        let metadata = validate_helper_capabilities(path)?;
        validate_helper_owner(path, metadata.uid())?;
    }
    Ok(())
}

#[cfg(unix)]
fn validate_helper_file_mode(path: &Path, metadata: &std::fs::Metadata) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    if !metadata.file_type().is_file() {
        return Err(format!(
            "privileged helper {} must be a regular file; {INSTALL_HINT}",
            path.display()
        ));
    }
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
    if mode & 0o6000 != 0 {
        return Err(format!(
            "privileged helper {} must not be setuid or setgid (mode {:o}); {INSTALL_HINT}",
            path.display(),
            mode & 0o7777
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn validate_helper_capabilities(path: &Path) -> Result<std::fs::Metadata, String> {
    use rustix::io::Errno;
    let Some(file) = crate::fs::guard::open_read_nofollow(path).map_err(|error| {
        format!(
            "cannot inspect privileged helper {}: {error}; {INSTALL_HINT}",
            path.display()
        )
    })?
    else {
        return Err(format!(
            "privileged helper {} is missing or inaccessible; {INSTALL_HINT}",
            path.display()
        ));
    };
    let metadata = file.metadata().map_err(|error| {
        format!(
            "cannot inspect privileged helper {}: {error}; {INSTALL_HINT}",
            path.display()
        )
    })?;
    validate_helper_file_mode(path, &metadata)?;
    match rustix::fs::fgetxattr_query(&file, "security.capability") {
        Ok(size) if size > 0 => Err(format!(
            "privileged helper {} must not carry file capabilities; {INSTALL_HINT}",
            path.display()
        )),
        Ok(_) => Ok(metadata),
        Err(Errno::NODATA | Errno::NOTSUP) => Ok(metadata),
        Err(error) => Err(format!(
            "cannot inspect privileged helper {} capabilities: {error}; {INSTALL_HINT}",
            path.display()
        )),
    }
}

/// Enforce the root-ownership rule for the privileged helper.
pub fn validate_helper_owner(path: &Path, uid: u32) -> Result<(), String> {
    if uid == 0 {
        Ok(())
    } else {
        Err(format!(
            "privileged helper {} must be owned by root (uid 0), not uid {uid}; {INSTALL_HINT}",
            path.display()
        ))
    }
}

/// Component accepted by the privileged helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivilegedComponent {
    Greetd,
    Regreet,
    Settings,
}

impl PrivilegedComponent {
    /// CLI name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Greetd => "greetd",
            Self::Regreet => "regreet",
            Self::Settings => "settings",
        }
    }

    /// Parse a helper component name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "greetd" => Some(Self::Greetd),
            "regreet" => Some(Self::Regreet),
            "settings" => Some(Self::Settings),
            _ => None,
        }
    }
}

fn allowed_root(component: PrivilegedComponent) -> PathBuf {
    match component {
        PrivilegedComponent::Settings => PathBuf::from("/etc/desktop-settings"),
        PrivilegedComponent::Greetd | PrivilegedComponent::Regreet => PathBuf::from("/etc/greetd"),
    }
}

fn allowed_target(root: &Path, component: PrivilegedComponent) -> PathBuf {
    root.join(match component {
        PrivilegedComponent::Greetd => "config.toml",
        PrivilegedComponent::Regreet => "regreet.toml",
        PrivilegedComponent::Settings => "config.yaml",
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

/// Private upload files owned by the current user and removed on drop.
#[doc(hidden)]
pub struct PrivateUpload {
    directory: PathBuf,
    original: PathBuf,
    proposed: PathBuf,
}

impl PrivateUpload {
    /// Private staging directory.
    #[must_use]
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// Original config snapshot staged for the helper.
    #[must_use]
    pub fn original_path(&self) -> &Path {
        &self.original
    }

    /// Proposed config staged for the helper.
    #[must_use]
    pub fn proposed_path(&self) -> &Path {
        &self.proposed
    }
}

impl Drop for PrivateUpload {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// Reject oversized uploads before any staging directory is created.
#[doc(hidden)]
pub fn validate_upload_sizes(original: &[u8], proposed: &[u8]) -> Result<(), String> {
    for (label, bytes) in [("original", original), ("proposed", proposed)] {
        if bytes.len() as u64 > MAX_CONFIG_BYTES {
            return Err(format!(
                "{label} configuration upload is larger than 1 MiB ({} bytes)",
                bytes.len()
            ));
        }
    }
    Ok(())
}

/// Create a private 0700 staging directory with 0600 original and proposed files.
#[doc(hidden)]
pub fn create_private_upload(original: &[u8], proposed: &[u8]) -> Result<PrivateUpload, String> {
    validate_upload_sizes(original, proposed)?;
    let base = std::env::temp_dir();
    for _ in 0..100 {
        let directory = base.join(format!(
            "desktop-settings-upload-{}-{}-{}",
            std::process::id(),
            now_nonce(),
            UPLOAD_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        match private::create_dir(&directory) {
            Ok(()) => {
                let upload = PrivateUpload {
                    original: directory.join("original"),
                    proposed: directory.join("proposed"),
                    directory,
                };
                private::write_file(&upload.original, original)
                    .map_err(|error| format!("cannot stage original config: {error}"))?;
                private::write_file(&upload.proposed, proposed)
                    .map_err(|error| format!("cannot stage proposed config: {error}"))?;
                return Ok(upload);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("cannot create private staging directory: {error}")),
        }
    }
    Err("cannot allocate a unique staging directory".to_owned())
}

/// Parent side: apply a validated draft through pkexec.
pub fn apply_with_pkexec(
    component: PrivilegedComponent,
    target: &Path,
    original: &[u8],
    proposed: &[u8],
    overwrite: bool,
) -> Result<ApplyOutcome, String> {
    apply_with_pkexec_with_timeout(
        component,
        target,
        original,
        proposed,
        overwrite,
        PKEXEC_TIMEOUT,
    )
}

/// Generous default timeout for one interactive polkit authorization.
pub const PKEXEC_TIMEOUT: Duration = Duration::from_secs(120);
const PKEXEC_OUTPUT_LIMIT: usize = 64 * 1024;
const PRIVILEGED_ERROR_STDERR_LIMIT: usize = 4096;

/// Format a failed privileged helper exit with bounded diagnostic stderr.
#[doc(hidden)]
pub fn format_privileged_apply_error(status: &std::process::ExitStatus, stderr: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr);
    let trimmed = stderr.trim();
    if trimmed.is_empty() {
        return format!("privileged apply failed with {status}");
    }
    let mut end = PRIVILEGED_ERROR_STDERR_LIMIT.min(trimmed.len());
    while end > 0 && !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    format!("privileged apply failed with {status}: {}", &trimmed[..end])
}

/// Parent side: apply a validated draft through pkexec with an explicit timeout.
#[doc(hidden)]
pub fn apply_with_pkexec_with_timeout(
    component: PrivilegedComponent,
    target: &Path,
    original: &[u8],
    proposed: &[u8],
    overwrite: bool,
    timeout: Duration,
) -> Result<ApplyOutcome, String> {
    validate_upload_sizes(original, proposed)?;
    let helper = helper_path();
    validate_helper(helper)?;
    let root = allowed_root(component);
    if proposed == original && validate_noop_target(&root, component, target, original, 0)? {
        return Ok(ApplyOutcome {
            target: target.to_path_buf(),
            backup: None,
            written: 0,
        });
    }
    let upload = create_private_upload(original, proposed)?;
    let mut command = Command::new("/usr/bin/pkexec");
    command
        .arg(helper)
        .arg("privileged-apply")
        .arg("--component")
        .arg(component.name())
        .arg("--target")
        .arg(target)
        .arg("--original")
        .arg(upload.original_path())
        .arg("--proposed")
        .arg(upload.proposed_path())
        .args(overwrite.then_some("--overwrite"));
    let captured = subprocess::run(
        &mut command,
        Limits {
            timeout,
            output_limit: PKEXEC_OUTPUT_LIMIT,
        },
    )
    .map_err(|error| match error {
        SubprocessError::Timeout { timeout } => format!("pkexec timed out after {timeout:?}"),
        SubprocessError::Spawn { source, .. } => format!("cannot run pkexec: {source}"),
        SubprocessError::Io(source) => format!("cannot read pkexec output: {source}"),
    });
    drop(upload);
    let captured = captured?;
    if !captured.status.success() {
        return Err(format_privileged_apply_error(
            &captured.status,
            &captured.stderr,
        ));
    }
    Ok(ApplyOutcome {
        target: target.to_path_buf(),
        backup: None,
        written: proposed.len(),
    })
}

#[cfg(unix)]
fn check_privileged_parent_metadata(
    parent: &Path,
    metadata: &std::fs::Metadata,
    expected_uid: u32,
) -> Result<u32, String> {
    use std::os::unix::fs::MetadataExt;
    if metadata.file_type().is_symlink() {
        return Err(format!(
            "system config parent directory {} must not be a symlink",
            parent.display()
        ));
    }
    if !metadata.is_dir() {
        return Err(format!(
            "system config parent directory {} is not a directory",
            parent.display()
        ));
    }
    if metadata.uid() != expected_uid {
        return if expected_uid == 0 {
            Err(format!(
                "system config parent directory {} must be owned by root (uid 0), not uid {}",
                parent.display(),
                metadata.uid()
            ))
        } else {
            Err(format!(
                "system config parent directory {} must be owned by uid {expected_uid}, not uid {}",
                parent.display(),
                metadata.uid()
            ))
        };
    }
    let mode = metadata.mode() & 0o777;
    if mode & 0o022 != 0 {
        return Err(format!(
            "system config parent directory {} must not be group- or world-writable (writable by group or others; mode {mode:o})",
            parent.display()
        ));
    }
    Ok(mode)
}

#[cfg(not(unix))]
fn check_privileged_parent_metadata(
    parent: &Path,
    _metadata: &std::fs::Metadata,
    _expected_uid: u32,
) -> Result<u32, String> {
    let _ = parent;
    Ok(0)
}

/// Validate existing parent and target metadata before skipping a no-op pkexec.
///
/// Returns `true` only when the no-op can safely skip the helper. Returns
/// `false` when the helper is needed to create or repair safe state.
#[doc(hidden)]
pub fn validate_noop_target(
    root: &Path,
    component: PrivilegedComponent,
    target: &Path,
    original: &[u8],
    expected_uid: u32,
) -> Result<bool, String> {
    let expected_target = allowed_target(root, component);
    if target != expected_target.as_path() {
        return Ok(false);
    }
    let Some(parent) = expected_target.parent() else {
        return Ok(false);
    };
    match std::fs::symlink_metadata(parent) {
        Ok(metadata) => {
            let mode = check_privileged_parent_metadata(parent, &metadata, expected_uid)?;
            if component == PrivilegedComponent::Settings && mode != 0o755 {
                // The installed helper repairs the parent mode; do not skip it.
                return Ok(false);
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(format!(
                "cannot inspect system config parent directory {}: {error}",
                parent.display()
            ));
        }
    }
    match std::fs::symlink_metadata(target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(format!(
                "system config {} must not be a symlink",
                target.display()
            ));
        }
        Ok(metadata) if !metadata.file_type().is_file() => {
            return Err(format!(
                "system config {} must be a regular file",
                target.display()
            ));
        }
        Ok(metadata) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                let mode = metadata.mode() & 0o777;
                if mode & 0o022 != 0 {
                    return Err(format!(
                        "system config {} must not be group- or world-writable (mode {mode:o})",
                        target.display()
                    ));
                }
                if metadata.uid() != expected_uid {
                    return if expected_uid == 0 {
                        Err(format!(
                            "system config {} must be owned by root (uid 0), not uid {}",
                            target.display(),
                            metadata.uid()
                        ))
                    } else {
                        Err(format!(
                            "system config {} must be owned by uid {expected_uid}, not uid {}",
                            target.display(),
                            metadata.uid()
                        ))
                    };
                }
            }
            #[cfg(not(unix))]
            let _ = expected_uid;
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!(
                "cannot inspect system config {}: {error}",
                target.display()
            ));
        }
    }
    Ok(target_matches_bytes(target, original))
}

fn now_nonce() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos())
}

fn pkexec_caller_uid() -> Result<u32, String> {
    let value = std::env::var("PKEXEC_UID")
        .map_err(|_| "PKEXEC_UID is missing; refusing privileged write".to_owned())?;
    value
        .parse::<u32>()
        .map_err(|_| "PKEXEC_UID is invalid; refusing privileged write".to_owned())
}

/// Whether this process runs with both real and effective uid 0.
#[doc(hidden)]
#[must_use]
pub fn is_privileged_root() -> bool {
    rustix::process::getuid().is_root() && rustix::process::geteuid().is_root()
}

/// Validate real and effective ids before trusting `PKEXEC_UID`.
pub fn validate_privileged_uids(real: u32, effective: u32) -> Result<(), String> {
    if real == 0 && effective == 0 {
        Ok(())
    } else {
        Err(format!(
            "privileged helper must run with real and effective uid 0 (got {real}/{effective}); refusing privileged write"
        ))
    }
}

/// Helper side: verify, validate, back up, and atomically write.
pub fn privileged_apply(
    component: PrivilegedComponent,
    target: &Path,
    original: &Path,
    proposed: &Path,
    overwrite: bool,
) -> Result<(), String> {
    validate_privileged_uids(
        rustix::process::getuid().as_raw(),
        rustix::process::geteuid().as_raw(),
    )?;
    let caller_uid = pkexec_caller_uid()?;
    privileged_apply_in(
        &allowed_root(component),
        component,
        target,
        original,
        proposed,
        overwrite,
        caller_uid,
    )
}

/// Testable helper with an explicit allowed root and caller UID.
#[doc(hidden)]
pub fn privileged_apply_in(
    root: &Path,
    component: PrivilegedComponent,
    target: &Path,
    original: &Path,
    proposed: &Path,
    overwrite: bool,
    caller_uid: u32,
) -> Result<(), String> {
    let expected_target = allowed_target(root, component);
    let parent = expected_target.parent().ok_or_else(|| {
        format!(
            "system config target {} has no parent directory",
            expected_target.display()
        )
    })?;
    ensure_privileged_parent(parent, component)?;
    validate_existing_privileged_target(&expected_target)?;
    let target = guard::resolve_target(target).map_err(|error| error.to_string())?;
    if target != expected_target {
        return Err(format!(
            "refusing privileged write outside {}",
            expected_target.display()
        ));
    }
    let original_bytes = read_private_file(original, caller_uid)?;
    let proposed_bytes = read_private_file(proposed, caller_uid)?;
    let current = guard::read(&target).map_err(|error| error.to_string())?;
    if !overwrite && current != original_bytes {
        return Err("configuration changed on disk; reload and retry".to_owned());
    }
    let text = String::from_utf8(proposed_bytes.clone())
        .map_err(|_| "invalid configuration: not UTF-8".to_owned())?;
    let parsed = match component {
        PrivilegedComponent::Greetd => GreetdConfig::parse(text).map(|_| ()).map_err(|_| ()),
        PrivilegedComponent::Regreet => RegreetConfig::parse(text).map(|_| ()).map_err(|_| ()),
        PrivilegedComponent::Settings => crate::system_config::SystemConfig::parse(&text)
            .map(|_| ())
            .map_err(|_| ()),
    };
    parsed.map_err(|()| "invalid configuration: parse error".to_owned())?;
    let current = guard::read(&target).map_err(|error| error.to_string())?;
    if !overwrite && current != original_bytes {
        return Err("configuration changed on disk; reload and retry".to_owned());
    }
    if proposed_bytes == current {
        return Ok(());
    }
    backup::create(&target).map_err(|error| error.to_string())?;
    let default_mode = match component {
        PrivilegedComponent::Settings => 0o644,
        PrivilegedComponent::Greetd | PrivilegedComponent::Regreet => 0o600,
    };
    let parent_mode = match component {
        PrivilegedComponent::Settings => 0o755,
        PrivilegedComponent::Greetd | PrivilegedComponent::Regreet => 0o700,
    };
    let write_result = if overwrite {
        atomic::write_with_parent_mode(&target, &proposed_bytes, default_mode, parent_mode)
    } else {
        atomic::write_if_unchanged_with_parent_mode(
            &target,
            &proposed_bytes,
            default_mode,
            &original_bytes,
            parent_mode,
        )
    };
    write_result.map_err(|error| match error {
        atomic::AtomicError::ExternalChange { .. } => {
            "configuration changed on disk; reload and retry".to_owned()
        }
        error => error.to_string(),
    })?;
    println!("applied {}", target.display());
    Ok(())
}

fn target_matches_bytes(path: &Path, expected: &[u8]) -> bool {
    match guard::read_optional_nofollow(path) {
        Ok(Some(current)) => current == expected,
        Ok(None) => expected.is_empty(),
        Err(_) => false,
    }
}

fn validate_existing_privileged_target(path: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(format!(
            "system config {} must not be a symlink",
            path.display()
        )),
        Ok(metadata) if !metadata.file_type().is_file() => Err(format!(
            "system config {} must be a regular file",
            path.display()
        )),
        Ok(metadata) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                let mode = metadata.mode() & 0o777;
                if mode & 0o022 != 0 {
                    return Err(format!(
                        "system config {} must not be group- or world-writable (mode {mode:o})",
                        path.display()
                    ));
                }
                // The installed helper runs as root (uid 0); test helpers use the
                // current effective uid.
                let expected_uid = rustix::process::geteuid().as_raw();
                if metadata.uid() != expected_uid {
                    return if expected_uid == 0 {
                        Err(format!(
                            "system config {} must be owned by root (uid 0), not uid {}",
                            path.display(),
                            metadata.uid()
                        ))
                    } else {
                        Err(format!(
                            "system config {} must be owned by uid {expected_uid}, not uid {}",
                            path.display(),
                            metadata.uid()
                        ))
                    };
                }
            }
            #[cfg(not(unix))]
            let _ = path;
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "cannot inspect system config {}: {error}",
            path.display()
        )),
    }
}

fn ensure_privileged_parent(parent: &Path, component: PrivilegedComponent) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

        let settings = component == PrivilegedComponent::Settings;
        let expected_uid = rustix::process::geteuid().as_raw();
        match std::fs::symlink_metadata(parent) {
            Ok(metadata) => {
                let mode = check_privileged_parent_metadata(parent, &metadata, expected_uid)?;
                if settings && mode != 0o755 {
                    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o755))
                        .map_err(|error| {
                            format!(
                                "cannot set mode 0755 on system config directory {}: {error}",
                                parent.display()
                            )
                        })?;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let mode = if settings { 0o755 } else { 0o700 };
                std::fs::DirBuilder::new()
                    .mode(mode)
                    .create(parent)
                    .map_err(|error| {
                        format!(
                            "cannot create system config directory {}: {error}",
                            parent.display()
                        )
                    })?;
                std::fs::set_permissions(parent, std::fs::Permissions::from_mode(mode)).map_err(
                    |error| {
                        format!(
                            "cannot set mode {mode:o} on system config directory {}: {error}",
                            parent.display()
                        )
                    },
                )?;
            }
            Err(error) => {
                return Err(format!(
                    "cannot inspect system config parent directory {}: {error}",
                    parent.display()
                ));
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (parent, component);
    }
    Ok(())
}

/// Validate the parent directory of a private upload.
#[doc(hidden)]
pub fn validate_private_parent(path: &Path, caller_uid: u32) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let metadata = std::fs::metadata(parent)
            .map_err(|error| format!("cannot inspect {}: {error}", parent.display()))?;
        if !metadata.is_dir() {
            return Err(format!("{} is not a directory", parent.display()));
        }
        if metadata.uid() != caller_uid {
            return Err(format!(
                "{} parent directory {} is not owned by the caller",
                path.display(),
                parent.display()
            ));
        }
        if metadata.mode() & 0o022 != 0 {
            return Err(format!(
                "{} parent directory {} is writable by group or others",
                path.display(),
                parent.display()
            ));
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (path, caller_uid);
    }
    Ok(())
}

fn read_private_file(path: &Path, caller_uid: u32) -> Result<Vec<u8>, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path).map_err(|error| {
        if error.raw_os_error() == Some(libc::ELOOP) {
            format!("{} is not a regular file", path.display())
        } else {
            format!("cannot open {}: {error}", path.display())
        }
    })?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?;
    if !metadata.file_type().is_file() {
        return Err(format!("{} is not a regular file", path.display()));
    }
    if metadata.len() > MAX_CONFIG_BYTES {
        return Err(format!("{} is larger than 1 MiB", path.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.mode() & 0o022 != 0 {
            return Err(format!("{} is writable by group or others", path.display()));
        }
        if metadata.nlink() != 1 {
            return Err(format!(
                "{} must not have multiple hard links",
                path.display()
            ));
        }
        if metadata.uid() != caller_uid {
            return Err(format!("{} is not owned by the caller", path.display()));
        }
    }
    #[cfg(not(unix))]
    {
        let _ = caller_uid;
    }
    validate_private_parent(path, caller_uid)?;
    guard::read_capped_file(path, file).map_err(|error| error.to_string())
}
