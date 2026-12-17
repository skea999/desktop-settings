//! COSMIC target intentionally skipped.
//!
//! Ursine writes `com.system76.CosmicTheme.Dark`/`.Light` and
//! `com.system76.CosmicTheme.Mode` through the `cosmic-config` and
//! `cosmic-theme` crates. Those crates are pinned as git dependencies in
//! Ursine, and this workspace's `deny.toml` allows no git sources. Writing the
//! per-field RON tree by hand would require duplicating the full libcosmic
//! theme schema and risks corrupting user themes, so the target stays
//! unavailable with an explicit detail instead.

use super::{ApplyOutcome, TargetResult, ThemingTarget};

/// Why the COSMIC target is unavailable, surfaced in status and apply reports.
pub(super) const UNAVAILABLE_DETAIL: &str = "cosmic-config writer unavailable: cosmic-config/cosmic-theme are git-only crates disallowed by deny.toml; COSMIC config left untouched";

/// Per-target result for a forced COSMIC apply.
pub(super) fn skipped() -> TargetResult {
    TargetResult {
        target: ThemingTarget::Cosmic,
        outcome: ApplyOutcome::Skipped,
        detail: Some(UNAVAILABLE_DETAIL.to_string()),
    }
}
