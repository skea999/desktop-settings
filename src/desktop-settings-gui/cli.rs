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

    /// Override the greetd config path for tests or alternate profiles.
    #[arg(long, value_name = "PATH", env = "DESKTOP_SETTINGS_GREETD_CONFIG")]
    pub greetd_config: Option<PathBuf>,

    /// Override the ReGreet config path for tests or alternate profiles.
    #[arg(long, value_name = "PATH", env = "DESKTOP_SETTINGS_REGREET_CONFIG")]
    pub regreet_config: Option<PathBuf>,

    /// Override the Veila config path for tests or alternate profiles.
    #[arg(long, value_name = "PATH", env = "DESKTOP_SETTINGS_VEILA_CONFIG")]
    pub veila_config: Option<PathBuf>,

    /// Override the Stasis config path for tests or alternate profiles.
    #[arg(long, value_name = "PATH", env = "DESKTOP_SETTINGS_STASIS_CONFIG")]
    pub stasis_config: Option<PathBuf>,

    /// Override the Raffi config path for tests or alternate profiles.
    #[arg(long, value_name = "PATH", env = "DESKTOP_SETTINGS_RAFFI_CONFIG")]
    pub raffi_config: Option<PathBuf>,

    /// Override the user log-notify config path for tests or alternate profiles.
    #[arg(long, value_name = "PATH", env = "DESKTOP_SETTINGS_LOG_NOTIFY_CONFIG")]
    pub log_notify_config: Option<PathBuf>,

    /// Override the system log-notify config source used by the copy button.
    #[arg(long, value_name = "PATH")]
    pub log_notify_system_config: Option<PathBuf>,

    /// Override the mimeapps.list path for tests or alternate profiles.
    #[arg(long, value_name = "PATH", env = "DESKTOP_SETTINGS_MIMEAPPS_CONFIG")]
    pub mimeapps_config: Option<PathBuf>,

    /// Override the user feature configuration path for tests or administrators.
    #[arg(long, value_name = "PATH")]
    pub settings_config: Option<PathBuf>,

    /// Override the interface language (for example `en-US` or `it-IT`).
    #[arg(long, value_name = "LANG", env = "DESKTOP_SETTINGS_LANG")]
    pub lang: Option<String>,
}
