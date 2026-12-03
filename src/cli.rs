//! Command-line surface. Paths are optional; the defaults are resolved by the
//! schema modules when they land.

use std::path::PathBuf;

use clap::Parser;

/// Daemon-free settings GUI for ashell and Niri.
#[derive(Debug, Clone, Parser)]
#[command(name = "desktop-settings", version, about)]
pub struct Args {
    /// Override the ashell config path for tests or alternate profiles.
    #[arg(long, value_name = "PATH", env = "DESKTOP_SETTINGS_ASHELL_CONFIG")]
    pub ashell_config: Option<PathBuf>,

    /// Override the Niri config path for tests or alternate profiles.
    #[arg(long, value_name = "PATH", env = "DESKTOP_SETTINGS_NIRI_CONFIG")]
    pub niri_config: Option<PathBuf>,

    /// Override the interface language (for example `en-US` or `it-IT`).
    #[arg(long, value_name = "LANG", env = "DESKTOP_SETTINGS_LANG")]
    pub lang: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_have_no_overrides() {
        let args = Args::try_parse_from(["desktop-settings"]).expect("parse defaults");

        assert!(args.ashell_config.is_none());
        assert!(args.niri_config.is_none());
        assert!(args.lang.is_none());
    }

    #[test]
    fn accepts_explicit_paths_and_language() {
        let args = Args::try_parse_from([
            "desktop-settings",
            "--ashell-config",
            "/tmp/ashell.toml",
            "--niri-config",
            "/tmp/niri.kdl",
            "--lang",
            "it-IT",
        ])
        .expect("parse explicit values");

        assert_eq!(
            args.ashell_config.as_deref(),
            Some(std::path::Path::new("/tmp/ashell.toml"))
        );
        assert_eq!(
            args.niri_config.as_deref(),
            Some(std::path::Path::new("/tmp/niri.kdl"))
        );
        assert_eq!(args.lang.as_deref(), Some("it-IT"));
    }
}
