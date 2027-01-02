#![forbid(unsafe_code)]
//! Headless `dsctl` command implementation.

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand, ValueEnum};
use desktop_settings_core::applications::{self, DesktopApp};
use desktop_settings_core::detect::{Component, Detection};
use desktop_settings_core::fs::apply::{self, ApplyError};
use desktop_settings_core::fs::guard;
use desktop_settings_core::paths::{
    ConfigPaths, PathOverrides, default_settings_path, validate_home_path,
};
use desktop_settings_core::prefs::Preferences;
use desktop_settings_core::privilege::{self, PrivilegedComponent};
use desktop_settings_core::subprocess::{self, Limits};
use desktop_settings_core::system_config::{self, Feature};
use desktop_settings_core::theming::{self, ApplyOutcome, ThemeApplyReport, ThemingStatus};
use desktop_settings_core::validate::{
    self, ASHELL_SCHEMA_VERSION, GREETD_SCHEMA_VERSION, NIRI_TARGET_VERSION, RAFFI_SCHEMA_VERSION,
    STASIS_SCHEMA_VERSION, VEILA_SCHEMA_VERSION, ValidationReport,
};
use desktop_settings_core::wallpaper::{self, ResizeMode};
use desktop_settings_i18n::{Locale, Translator};
use desktop_settings_model::ashell::{self, AshellConfig, AshellValues};
use desktop_settings_model::greetd::{self, GreetdConfig, GreetdValues};
use desktop_settings_model::log_notify::{self, LogNotifyConfig, LogNotifyValues};
use desktop_settings_model::mimeapps::{self, MimeappsConfig, MimeappsValues, ROLES};
use desktop_settings_model::niri::{self, NiriConfig, NiriValues};
use desktop_settings_model::raffi::{self, RaffiConfig, RaffiValues};
use desktop_settings_model::regreet::{self, RegreetConfig, RegreetValues};
use desktop_settings_model::stasis::{
    self, StasisAction, StasisConfig, StasisDefaults, StasisPattern, StasisProfile, StasisValues,
    valid_action_name, valid_profile_name,
};
use desktop_settings_model::veila::{
    self, AvatarVisual, BackdropVisual, BatteryVisual, CapsLockVisual, ClockVisual, DateVisual,
    EyeVisual, GridVisual, InputVisual, KeyboardVisual, LayerVisual, NowPlayingArtworkVisual,
    NowPlayingTextVisual, NowPlayingVisual, OutputsVisual, PaletteVisual, PlaceholderVisual,
    PowerButtonVisual, PowerStatusVisual, PowerVisual, RevealVisual, StatusVisual, UsernameVisual,
    VeilaConfig, VeilaValues, Visuals, WeatherIconVisual, WeatherLocationVisual,
    WeatherTemperatureVisual, WeatherVisual,
};
use iced_headerbar::{Gtk4Appearance, WindowButton};
use toml_edit::{DocumentMut, InlineTable, Item, Table, TableLike, Value};

const NIRI_VERSION_TIMEOUT: Duration = Duration::from_secs(2);
const NIRI_VERSION_OUTPUT_LIMIT: usize = 8 * 1024;
const NIRI_THEMING_NOTICE: &str = "note: Niri color fields are managed by uniform theming; edits can be overwritten by `dsctl theming apply`";
const RAFFI_THEMING_NOTICE: &str = "note: Raffi theme fields are managed by uniform theming; edits can be overwritten by `dsctl theming apply`";
const VEILA_THEMING_NOTICE: &str = "note: Veila theme fields are managed by uniform theming; edits can be overwritten by `dsctl theming apply`";

fn print_app_theming_notice(component: ComponentArg) {
    match component {
        ComponentArg::Niri => eprintln!("{NIRI_THEMING_NOTICE}"),
        ComponentArg::Raffi => eprintln!("{RAFFI_THEMING_NOTICE}"),
        ComponentArg::Veila => eprintln!("{VEILA_THEMING_NOTICE}"),
        _ => {}
    }
}

/// Headless operations for desktop-settings.
#[derive(Debug, Parser)]
#[command(name = "dsctl", version, about)]
pub struct Cli {
    /// Override the interface language (for example `en-US` or `it-IT`).
    #[arg(
        long,
        global = true,
        value_name = "LANG",
        env = "DESKTOP_SETTINGS_LANG"
    )]
    pub lang: Option<String>,

    /// Override the user feature configuration path for tests or administrators.
    #[arg(long, global = true, value_name = "PATH")]
    pub settings_config: Option<PathBuf>,

    /// Override the mimeapps.list path for tests or alternate profiles.
    #[arg(
        long,
        global = true,
        value_name = "PATH",
        env = "DESKTOP_SETTINGS_MIMEAPPS_CONFIG"
    )]
    pub mimeapps_config: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

/// Commands exposed by `dsctl`.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Report detected binaries.
    Detect,
    /// Print the managed values of one component.
    Show {
        component: ComponentArg,
        /// Override the config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Emit JSON suitable for `dsctl apply --data`.
        #[arg(long)]
        json: bool,
    },
    /// Validate one component config with its installed validator.
    Validate {
        component: ComponentArg,
        /// Override the config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Validate this draft content instead of the file on disk. With
        /// `--config`, that path supplies the Niri include base directory.
        #[arg(long, value_name = "TEXT")]
        data: Option<String>,
    },
    /// Hidden helper installed at the fixed path and run by pkexec to write
    /// root-owned greeter configs.
    #[command(hide = true, name = "privileged-apply")]
    PrivilegedApply {
        #[arg(long, value_name = "NAME")]
        component: String,
        #[arg(long, value_name = "PATH")]
        target: PathBuf,
        #[arg(long, value_name = "PATH")]
        original: PathBuf,
        #[arg(long, value_name = "PATH")]
        proposed: PathBuf,
        #[arg(long)]
        overwrite: bool,
    },
    /// Inspect or change XDG default applications.
    Apps {
        #[command(subcommand)]
        command: AppsCommand,
    },
    /// Inspect and change feature configuration.
    Settings {
        #[command(subcommand)]
        command: SettingsCommand,
    },
    /// Inspect the Ashell palette or apply uniform desktop theming.
    Theming {
        #[command(subcommand)]
        command: ThemingCommand,
    },
    /// Change the wallpaper with `awww img` and persist the Niri startup entry.
    /// Requires `features.legacy_awww: true` in the feature configuration.
    Awww {
        /// Wallpaper image path.
        #[arg(long, value_name = "PATH", conflicts_with = "remove")]
        image: Option<PathBuf>,
        /// Resize mode passed to awww img; stored as the user preference.
        #[arg(
            long,
            value_enum,
            value_name = "MODE",
            requires = "image",
            conflicts_with = "remove"
        )]
        resize: Option<ResizeArg>,
        /// Remove the wallpaper and daemon startup entries.
        #[arg(long)]
        remove: bool,
        /// Override the Niri config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Replace the config even after an external change.
        #[arg(long)]
        overwrite: bool,
    },
    /// Set the FeralOS awww-session wallpaper without editing Niri config.
    AwwwSession {
        /// Wallpaper image path.
        #[arg(long, value_name = "PATH")]
        image: PathBuf,
        /// Resize mode passed to awww img; stored as the user preference.
        #[arg(long, value_enum, value_name = "MODE")]
        resize: Option<ResizeArg>,
        /// Emit JSON.
        #[arg(long)]
        json: bool,
    },
    /// Set one managed field, validate, back up, and apply.
    Set {
        component: ComponentArg,
        /// Dotted field path (TOML, KDL, RUNE, or YAML depending on component).
        #[arg(long, value_name = "PATH")]
        path: String,
        /// Field value, for example `150`, `"Bottom"`, or `[ "a", "b" ]`.
        #[arg(long, value_name = "VALUE", allow_hyphen_values = true)]
        value: String,
        /// Override the config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Replace a file that changed since it was read.
        #[arg(long)]
        overwrite: bool,
    },
    /// Add, update, delete, or move one list item, validate, back up, and write.
    Item {
        component: ComponentArg,
        kind: ItemKind,
        action: ItemAction,
        /// Item identity: output name, environment name, bind key, or custom name.
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Item position for spawn entries or explicit index operations.
        #[arg(long, value_name = "INDEX")]
        index: Option<usize>,
        /// Parent rule identity for rule exclude operations.
        #[arg(long, value_name = "NAME")]
        rule: Option<String>,
        /// Parent rule index for ambiguous rule exclude operations.
        #[arg(long, value_name = "INDEX")]
        rule_index: Option<usize>,
        /// JSON object for add/update.
        #[arg(long, value_name = "JSON")]
        data: Option<String>,
        /// Remove this top-level JSON key from an updated item (repeatable).
        #[arg(long = "clear", value_name = "KEY")]
        clear: Vec<String>,
        /// Destination index for move.
        #[arg(long, value_name = "INDEX")]
        to: Option<usize>,
        /// Target Stasis profile for profile-scoped list and action items.
        #[arg(long, value_name = "NAME")]
        profile: Option<String>,
        /// Override the config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Replace a file that changed since it was read.
        #[arg(long)]
        overwrite: bool,
    },
    /// Apply a full JSON values document, validate, back up, and write.
    Apply {
        component: ComponentArg,
        /// JSON object with the component values (as printed by `show --json`).
        #[arg(long, value_name = "JSON")]
        data: String,
        /// Override the config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Replace a file that changed since it was read.
        #[arg(long)]
        overwrite: bool,
    },
    /// Reset a config to defaults, validate, back up, and apply.
    Reset {
        component: ComponentArg,
        /// Override the config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Replace a file that changed since it was read.
        #[arg(long)]
        overwrite: bool,
    },
    /// Copy the system config into the user config (log-notify only).
    CopySystemConfig {
        component: ComponentArg,
        /// Override the system config source path.
        #[arg(long, value_name = "PATH")]
        system_config: Option<PathBuf>,
        /// Replace an existing user config.
        #[arg(long)]
        overwrite: bool,
    },
    /// Read or write stored preferences.
    Preferences {
        /// Set the language, for example `en-US` or `it-IT`.
        #[arg(long, value_name = "LANG")]
        lang: Option<String>,
        /// Set the stored awww resize mode.
        #[arg(long = "awww-resize", value_enum, value_name = "MODE")]
        awww_resize: Option<ResizeArg>,
    },
    /// Show version, schema, and detected binaries.
    About,
}

/// awww wallpaper resize mode accepted by subcommands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ResizeArg {
    No,
    Crop,
    Fit,
    Stretch,
}

impl From<ResizeArg> for ResizeMode {
    fn from(value: ResizeArg) -> Self {
        match value {
            ResizeArg::No => Self::No,
            ResizeArg::Crop => Self::Crop,
            ResizeArg::Fit => Self::Fit,
            ResizeArg::Stretch => Self::Stretch,
        }
    }
}

/// Component argument accepted by subcommands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ComponentArg {
    Ashell,
    Niri,
    Greetd,
    Regreet,
    Veila,
    Stasis,
    Raffi,
    LogNotify,
}

/// Feature configuration subcommands.
#[derive(Debug, Subcommand)]
pub enum SettingsCommand {
    /// Show the loaded feature flags and configuration path.
    Show {
        /// Emit JSON.
        #[arg(long)]
        json: bool,
    },
    /// Enable or disable one feature.
    Set {
        /// Feature key, for example `legacy_awww` or `niri`.
        feature: String,
        /// `true` or `false`.
        value: String,
    },
}

/// Editable list section for per-item operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ItemKind {
    Outputs,
    Environment,
    Spawn,
    Binds,
    #[value(
        alias = "recent-windows-bind",
        alias = "recent-binds",
        alias = "mru-binds"
    )]
    RecentWindowsBinds,
    Workspaces,
    WindowRules,
    LayerRules,
    WindowExcludes,
    LayerExcludes,
    LayoutPresetColumnWidths,
    LayoutPresetWindowHeights,
    SwitchLidOpen,
    SwitchLidClose,
    SwitchTabletModeOn,
    SwitchTabletModeOff,
    OutputHotCorners,
    OutputModeline,
    TabletCalibrationMatrix,
    TouchCalibrationMatrix,
    CustomModules,
    CustomButtons,
    #[value(alias = "module-left")]
    ModulesLeft,
    #[value(alias = "module-center")]
    ModulesCenter,
    #[value(alias = "module-right")]
    ModulesRight,
    #[value(alias = "notification-blocklist")]
    NotificationsBlocklist,
    TrayBlocklist,
    #[value(alias = "disk-mounts", alias = "system-info-mounts")]
    SystemInfoDiskMounts,
    #[value(alias = "indicators")]
    SettingsIndicators,
    #[value(alias = "workspace-names")]
    WorkspacesNames,
    #[value(alias = "system-indicators")]
    SystemInfoIndicators,
    #[value(alias = "formats")]
    TempoFormats,
    #[value(alias = "timezones")]
    TempoTimezones,
    #[value(alias = "media-indicator-fields", alias = "indicator-fields")]
    MediaPlayerIndicatorFields,
    #[value(alias = "workspace-colors")]
    AppearanceWorkspaceColors,
    #[value(alias = "special-workspace-colors")]
    AppearanceSpecialWorkspaceColors,
    Env,
    WebSearch,
    BackgroundOutputs,
    SlideshowFiles,
    LayeredBlobs,
    NowPlayingInclude,
    NowPlayingExclude,
    VisualsBackdrop,
    VisualsLayer,
    GameBlacklist,
    ExtraGames,
    MediaBlacklist,
    InhibitApps,
    SuspendInhibitApps,
    SuspendInhibitMedia,
    ActionBlocks,
    AcActionBlocks,
    BatteryActionBlocks,
    Profiles,
    Sources,
}

/// Applications subcommands.
#[derive(Debug, Subcommand)]
pub enum AppsCommand {
    /// List installed applications.
    List {
        /// Filter by name or desktop ID.
        #[arg(long, default_value = "")]
        search: String,
    },
    /// Print current default associations.
    Show {
        /// Role: browser, mail, files, image, video, audio, pdf, editor.
        #[arg(long, value_enum)]
        role: Option<RoleArg>,
        /// MIME type, for example `application/pdf`.
        #[arg(long = "type", conflicts_with = "role")]
        mime_type: Option<String>,
    },
    /// Set the default application for a role or MIME type.
    Set {
        /// Role: browser, mail, files, image, video, audio, pdf, editor.
        #[arg(long, value_enum)]
        role: Option<RoleArg>,
        /// MIME type, for example `application/pdf`.
        #[arg(long = "type", conflicts_with = "role")]
        mime_type: Option<String>,
        /// Desktop file ID, for example `firefox.desktop`.
        #[arg(long)]
        desktop: String,
    },
    /// Remove the user default for a role or MIME type.
    Reset {
        /// Role: browser, mail, files, image, video, audio, pdf, editor.
        #[arg(long, value_enum)]
        role: Option<RoleArg>,
        /// MIME type, for example `application/pdf`.
        #[arg(long = "type", conflicts_with = "role")]
        mime_type: Option<String>,
    },
}

/// Common application role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RoleArg {
    Browser,
    Mail,
    Files,
    Image,
    Video,
    Audio,
    Pdf,
    Editor,
}

impl RoleArg {
    fn name(self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::Mail => "mail",
            Self::Files => "files",
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Pdf => "pdf",
            Self::Editor => "editor",
        }
    }
}

/// Theming inspection and apply subcommands.
#[derive(Debug, Clone, Subcommand)]
pub enum ThemingCommand {
    /// Report theming availability, target detection, and the minimize toggle.
    Status {
        /// Override the Ashell config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Emit JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show the normalized palette, fonts, mode, and target availability.
    Show {
        /// Override the Ashell config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Emit JSON.
        #[arg(long)]
        json: bool,
    },
    /// Apply the Ashell palette to every available desktop target.
    Apply {
        /// Override the Ashell config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Emit JSON.
        #[arg(long)]
        json: bool,
        /// Include the minimize button in the COSMIC-style window controls.
        #[arg(
            long,
            value_name = "BOOL",
            value_parser = clap::value_parser!(bool),
            conflicts_with = "no_minimize"
        )]
        show_minimize: Option<bool>,
        /// Alias for `--show-minimize false`.
        #[arg(long, conflicts_with = "show_minimize")]
        no_minimize: bool,
        /// Include the maximize button in the COSMIC-style window controls.
        #[arg(
            long,
            value_name = "BOOL",
            value_parser = clap::value_parser!(bool),
            conflicts_with = "no_maximize"
        )]
        show_maximize: Option<bool>,
        /// Alias for `--show-maximize false`.
        #[arg(long, conflicts_with = "show_maximize")]
        no_maximize: bool,
        /// Include the close button in the COSMIC-style window controls.
        #[arg(
            long,
            value_name = "BOOL",
            value_parser = clap::value_parser!(bool),
            conflicts_with = "no_close"
        )]
        show_close: Option<bool>,
        /// Alias for `--show-close false`.
        #[arg(long, conflicts_with = "show_close")]
        no_close: bool,
    },
}

/// Operation on one list item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ItemAction {
    Add,
    Update,
    Delete,
    Move,
    Rename,
}

impl ComponentArg {
    fn label(self) -> &'static str {
        match self {
            Self::Ashell => "ashell",
            Self::Niri => "niri",
            Self::Greetd => "greetd",
            Self::Regreet => "regreet",
            Self::Veila => "veila",
            Self::Stasis => "stasis",
            Self::Raffi => "raffi",
            Self::LogNotify => "log-notify",
        }
    }
}

impl From<ComponentArg> for Component {
    fn from(value: ComponentArg) -> Self {
        match value {
            ComponentArg::Ashell => Self::Ashell,
            ComponentArg::Niri => Self::Niri,
            ComponentArg::Greetd => Self::Greetd,
            ComponentArg::Regreet => Self::Regreet,
            ComponentArg::Veila => Self::Veila,
            ComponentArg::Stasis => Self::Stasis,
            ComponentArg::Raffi => Self::Raffi,
            ComponentArg::LogNotify => Self::LogNotify,
        }
    }
}

/// Run the CLI with the process arguments.
pub fn run() -> ExitCode {
    if running_as_helper() {
        let args: Vec<OsString> = env::args_os().skip(1).collect();
        if let Err(message) = privilege::helper_args_allowed(&args) {
            eprintln!("dsctl: {message}");
            return ExitCode::from(2);
        }
        let cli = match Cli::try_parse_from(std::iter::once(OsString::from("dsctl")).chain(args)) {
            Ok(cli) => cli,
            Err(error) => {
                eprintln!("dsctl: {error}");
                return ExitCode::from(2);
            }
        };
        return execute_cli(cli);
    }
    let cli = Cli::parse();
    execute_cli(cli)
}

fn running_as_helper() -> bool {
    let Ok(current) = env::current_exe() else {
        return false;
    };
    if privilege::is_helper_invocation(&current) {
        return true;
    }
    std::fs::canonicalize(&current)
        .is_ok_and(|canonical| privilege::is_helper_invocation(&canonical))
}

fn execute_cli(cli: Cli) -> ExitCode {
    match execute(cli) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("dsctl: {}", error.message);
            ExitCode::from(error.code)
        }
    }
}

fn execute(cli: Cli) -> Result<ExitCode, CliError> {
    let Cli {
        lang,
        settings_config,
        mimeapps_config,
        command,
    } = cli;
    let settings_path = match settings_config {
        Some(path) => path,
        None => default_settings_path().map_err(failure)?,
    };
    match command {
        Command::Detect => detect(lang.as_deref(), &settings_path),
        Command::Show {
            component,
            config,
            json,
        } => print_values(component, config.as_deref(), json, &settings_path),
        Command::Validate {
            component,
            config,
            data,
        } => validate_component(
            component,
            config.as_deref(),
            data.as_deref(),
            &settings_path,
        ),
        Command::Set {
            component,
            path,
            value,
            config,
            overwrite,
        } => set_component(
            component,
            &path,
            &value,
            config.as_deref(),
            overwrite,
            &settings_path,
        ),
        Command::Item {
            component,
            kind,
            action,
            key,
            index,
            rule,
            rule_index,
            data,
            clear,
            to,
            profile,
            config,
            overwrite,
        } => item_command(
            component,
            kind,
            action,
            key.as_deref(),
            index,
            rule.as_deref(),
            rule_index,
            data.as_deref(),
            &clear,
            to,
            profile.as_deref(),
            config.as_deref(),
            overwrite,
            &settings_path,
        ),
        Command::Apply {
            component,
            data,
            config,
            overwrite,
        } => apply_values(
            component,
            &data,
            config.as_deref(),
            overwrite,
            &settings_path,
        ),
        Command::Reset {
            component,
            config,
            overwrite,
        } => reset_component(component, config.as_deref(), overwrite, &settings_path),
        Command::CopySystemConfig {
            component,
            system_config,
            overwrite,
        } => copy_system_config(
            component,
            system_config.as_deref(),
            overwrite,
            &settings_path,
        ),
        Command::Awww {
            image,
            resize,
            remove,
            config,
            overwrite,
        } => {
            let detection = Detection::detect_with_settings(&settings_path);
            require_system_config(&detection)?;
            if !detection.feature_enabled(Feature::LegacyAwww) {
                return Err(failure(format!(
                    "legacy awww/Niri integration is disabled in {} (set features.legacy_awww: true)",
                    detection.system_config_path().display()
                )));
            }
            if remove {
                awww_remove(config.as_deref(), overwrite, &detection)
            } else if let Some(image) = image {
                awww_set(
                    &image,
                    resize.map(Into::into),
                    config.as_deref(),
                    overwrite,
                    &detection,
                )
            } else {
                Err(failure("awww needs --image or --remove"))
            }
        }
        Command::AwwwSession {
            image,
            resize,
            json,
        } => awww_session(&image, resize.map(Into::into), json, &settings_path),
        Command::Settings { command } => settings_command(command, &settings_path),
        Command::PrivilegedApply {
            component,
            target,
            original,
            proposed,
            overwrite,
        } => privileged_apply(&component, &target, &original, &proposed, overwrite),
        Command::Apps { command } => {
            apps_command(command, &settings_path, mimeapps_config.as_deref())
        }
        Command::Theming { command } => theming_command(command, &settings_path),
        Command::Preferences { lang, awww_resize } => {
            preferences(lang.as_deref(), awww_resize.map(Into::into))
        }
        Command::About => {
            print_about(&settings_path);
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn detect(explicit: Option<&str>, settings_path: &Path) -> Result<ExitCode, CliError> {
    let stored = ConfigPaths::resolve(&PathOverrides::default())
        .ok()
        .and_then(|paths| Preferences::load(&paths.preferences).ok())
        .and_then(|preferences| preferences.language);
    let lc_all = env::var("LC_ALL").ok();
    let lc_messages = env::var("LC_MESSAGES").ok();
    let lang = env::var("LANG").ok();
    let locale = Locale::resolve(
        explicit.or(stored.as_deref()),
        lc_all.as_deref(),
        lc_messages.as_deref(),
        lang.as_deref(),
    );
    let translator = Translator::new(locale).map_err(failure)?;
    let detection = Detection::detect_with_settings(settings_path);
    if let Some(error) = detection.system_config_error() {
        eprintln!("dsctl: warning: {error}; gated features disabled");
    }
    print_detection(&detection, &translator);
    Ok(ExitCode::SUCCESS)
}

fn print_detection(detection: &Detection, translator: &Translator) {
    let available = translator.text("status-available");
    let missing = translator.text("status-missing");
    let disabled = translator.text("status-disabled");
    let path_or_missing = |path: Option<&Path>| {
        path.map_or_else(|| missing.clone(), |path| path.display().to_string())
    };
    let availability = |component: Component| {
        if detection.is_available(component) {
            available.clone()
        } else if !detection.feature_enabled(component.feature()) {
            disabled.clone()
        } else {
            missing.clone()
        }
    };
    println!("ashell: {}", path_or_missing(detection.ashell.as_deref()));
    println!(
        "ashell-validate: {}",
        path_or_missing(detection.ashell_validate.as_deref())
    );
    println!("ashell available: {}", availability(Component::Ashell));
    println!("niri: {}", path_or_missing(detection.niri.as_deref()));
    println!("niri available: {}", availability(Component::Niri));
    println!("greetd: {}", path_or_missing(detection.greetd.as_deref()));
    println!(
        "greetd-validate: {}",
        path_or_missing(detection.greetd_validate.as_deref())
    );
    println!("greetd available: {}", availability(Component::Greetd));
    println!("regreet: {}", path_or_missing(detection.regreet.as_deref()));
    println!("regreet available: {}", availability(Component::Regreet));
    println!("veila: {}", path_or_missing(detection.veila.as_deref()));
    println!(
        "veila-validate: {}",
        path_or_missing(detection.veila_validate.as_deref())
    );
    println!("veila available: {}", availability(Component::Veila));
    println!("stasis: {}", path_or_missing(detection.stasis.as_deref()));
    println!(
        "stasis-validate: {}",
        path_or_missing(detection.stasis_validate.as_deref())
    );
    println!("stasis available: {}", availability(Component::Stasis));
    println!("raffi: {}", path_or_missing(detection.raffi.as_deref()));
    println!(
        "raffi-validate: {}",
        path_or_missing(detection.raffi_validate.as_deref())
    );
    println!("raffi available: {}", availability(Component::Raffi));
    println!(
        "log-notify: {}",
        path_or_missing(detection.log_notify.as_deref())
    );
    println!(
        "log-notify available: {}",
        availability(Component::LogNotify)
    );
    println!("awww: {}", path_or_missing(detection.awww.as_deref()));
    println!("awww available: {}", availability(Component::Awww));
    println!(
        "awww-session: {}",
        path_or_missing(detection.awww_session.as_deref())
    );
    println!(
        "awww-session available: {}",
        availability(Component::AwwwSession)
    );
}

fn require_system_config(detection: &Detection) -> Result<(), CliError> {
    if let Some(error) = detection.system_config_error() {
        return Err(failure(error.to_owned()));
    }
    Ok(())
}

fn require_component_enabled(
    component: ComponentArg,
    detection: &Detection,
) -> Result<(), CliError> {
    require_system_config(detection)?;
    let target: Component = component.into();
    if detection.feature_enabled(target.feature()) {
        return Ok(());
    }
    Err(failure(format!(
        "{} is disabled in {} (features.{} is false)",
        component.label(),
        detection.system_config_path().display(),
        target.feature().key()
    )))
}

fn require_component_available(
    component: ComponentArg,
    detection: &Detection,
) -> Result<(), CliError> {
    require_component_enabled(component, detection)?;
    let target: Component = component.into();
    if detection.is_available(target) {
        return Ok(());
    }
    let message = match target {
        Component::Ashell if detection.ashell.is_none() => "ashell not found on PATH".to_owned(),
        Component::Ashell => "ashell-validate not found on PATH".to_owned(),
        Component::Greetd if detection.greetd.is_none() => "greetd not found on PATH".to_owned(),
        Component::Greetd => "greetd-validate not found on PATH".to_owned(),
        Component::Veila if detection.veila.is_none() => "veila not found on PATH".to_owned(),
        Component::Veila => "veila-validate not found on PATH".to_owned(),
        Component::Stasis if detection.stasis.is_none() => "stasis not found on PATH".to_owned(),
        Component::Stasis => "stasis-validate not found on PATH".to_owned(),
        Component::Raffi if detection.raffi.is_none() => "raffi not found on PATH".to_owned(),
        Component::Raffi => "raffi-validate not found on PATH".to_owned(),
        Component::LogNotify => "log-notify not found on PATH".to_owned(),
        other => format!("{} not found on PATH", other.binary()),
    };
    Err(failure(message))
}

fn print_values(
    component: ComponentArg,
    config: Option<&Path>,
    json: bool,
    settings_path: &Path,
) -> Result<ExitCode, CliError> {
    let detection = Detection::detect_with_settings(settings_path);
    require_component_available(component, &detection)?;
    let path = config_path(component, config)?;
    let source = read_text(&path)?;
    match component {
        ComponentArg::Greetd => {
            let validator = detection
                .greetd_validate
                .ok_or_else(|| failure("greetd-validate not found on PATH"))?;
            let report = validate::validate_greetd_file(&validator, &path)
                .map_err(|error| failure(error.to_string()))?;
            match validation_outcome(&report) {
                ValidationOutcome::Valid => {}
                ValidationOutcome::Rejected => {
                    print_report(&report);
                    return Ok(ExitCode::from(1));
                }
                ValidationOutcome::Runtime => {
                    print_report(&report);
                    return Err(validator_runtime_error(&report));
                }
            }
        }
        ComponentArg::Veila => {
            let validator = detection
                .veila_validate
                .ok_or_else(|| failure("veila-validate not found on PATH"))?;
            let report = validate::validate_veila_file(&validator, &path)
                .map_err(|error| failure(error.to_string()))?;
            match validation_outcome(&report) {
                ValidationOutcome::Valid => {}
                ValidationOutcome::Rejected => {
                    print_report(&report);
                    return Ok(ExitCode::from(1));
                }
                ValidationOutcome::Runtime => {
                    print_report(&report);
                    return Err(validator_runtime_error(&report));
                }
            }
        }
        ComponentArg::Stasis => {
            let validator = detection
                .stasis_validate
                .ok_or_else(|| failure("stasis-validate not found on PATH"))?;
            let report = validate::validate_stasis_file(&validator, &path)
                .map_err(|error| failure(error.to_string()))?;
            match validation_outcome(&report) {
                ValidationOutcome::Valid => {}
                ValidationOutcome::Rejected => {
                    print_report(&report);
                    return Ok(ExitCode::from(1));
                }
                ValidationOutcome::Runtime => {
                    print_report(&report);
                    return Err(validator_runtime_error(&report));
                }
            }
        }
        ComponentArg::Raffi => {
            let validator = detection
                .raffi_validate
                .ok_or_else(|| failure("raffi-validate not found on PATH"))?;
            let report = validate::validate_raffi_file(&validator, &path)
                .map_err(|error| failure(error.to_string()))?;
            match validation_outcome(&report) {
                ValidationOutcome::Valid => {}
                ValidationOutcome::Rejected => {
                    print_report(&report);
                    return Ok(ExitCode::from(1));
                }
                ValidationOutcome::Runtime => {
                    print_report(&report);
                    return Err(validator_runtime_error(&report));
                }
            }
        }
        ComponentArg::LogNotify => {
            let validator = detection
                .log_notify
                .as_deref()
                .ok_or_else(|| failure("log-notify not found on PATH"))?;
            let report = validate::validate_log_notify_file(validator, &path)
                .map_err(|error| failure(error.to_string()))?;
            match validation_outcome(&report) {
                ValidationOutcome::Valid => {}
                ValidationOutcome::Rejected => {
                    print_report(&report);
                    return Ok(ExitCode::from(1));
                }
                ValidationOutcome::Runtime => {
                    print_report(&report);
                    return Err(validator_runtime_error(&report));
                }
            }
        }
        _ => {}
    }
    match component {
        ComponentArg::Ashell => {
            let config = AshellConfig::parse(source).map_err(invalid)?;
            if json {
                let rendered = serde_json::to_string_pretty(config.values()).map_err(invalid)?;
                println!("{rendered}");
            } else {
                let rendered = toml::to_string_pretty(config.values()).map_err(invalid)?;
                print!("{rendered}");
            }
        }
        ComponentArg::Niri => {
            let config = NiriConfig::parse(source).map_err(invalid)?;
            let rendered = serde_json::to_string_pretty(config.values()).map_err(invalid)?;
            println!("{rendered}");
            print_app_theming_notice(component);
        }
        ComponentArg::Regreet => {
            let config = RegreetConfig::parse(source).map_err(invalid)?;
            if json {
                let rendered = serde_json::to_string_pretty(config.values()).map_err(invalid)?;
                println!("{rendered}");
            } else {
                let rendered = toml::to_string_pretty(config.values()).map_err(invalid)?;
                print!("{rendered}");
            }
        }
        ComponentArg::Veila => {
            let config = VeilaConfig::parse(source).map_err(invalid)?;
            if json {
                let rendered = serde_json::to_string_pretty(config.values()).map_err(invalid)?;
                println!("{rendered}");
            } else {
                let rendered = toml::to_string_pretty(config.values()).map_err(invalid)?;
                print!("{rendered}");
            }
            print_app_theming_notice(component);
        }
        ComponentArg::Stasis => {
            let config = StasisConfig::parse(source).map_err(invalid)?;
            let rendered = serde_json::to_string_pretty(config.values()).map_err(invalid)?;
            println!("{rendered}");
        }
        ComponentArg::Raffi => {
            let config = RaffiConfig::parse(source).map_err(invalid)?;
            let rendered = serde_json::to_string_pretty(config.values()).map_err(invalid)?;
            println!("{rendered}");
            print_app_theming_notice(component);
        }
        ComponentArg::Greetd => {
            let config = GreetdConfig::parse(source).map_err(invalid)?;
            if json {
                let rendered = serde_json::to_string_pretty(config.values()).map_err(invalid)?;
                println!("{rendered}");
            } else {
                let rendered = toml::to_string_pretty(config.values()).map_err(invalid)?;
                print!("{rendered}");
            }
        }
        ComponentArg::LogNotify => {
            let config = LogNotifyConfig::parse(source).map_err(invalid)?;
            if json {
                let rendered = serde_json::to_string_pretty(config.values()).map_err(invalid)?;
                println!("{rendered}");
            } else {
                let rendered = toml::to_string_pretty(config.values()).map_err(invalid)?;
                print!("{rendered}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn theming_overrides(config: Option<&Path>) -> PathOverrides {
    PathOverrides {
        ashell: config.map(Path::to_path_buf),
        ..PathOverrides::default()
    }
}

fn current_system_appearance() -> Result<Gtk4Appearance, CliError> {
    let home = theming::user_home().map_err(failure)?;
    let roots = theming::ThemeRoots::from_env(&home).map_err(failure)?;
    Ok(iced_headerbar::read_gtk4_appearance(&roots.config_home))
}

fn window_button_name(button: WindowButton) -> &'static str {
    match button {
        WindowButton::Minimize => "minimize",
        WindowButton::Maximize => "maximize",
        WindowButton::Close => "close",
    }
}

fn button_names(buttons: &[WindowButton]) -> Vec<&'static str> {
    buttons.iter().copied().map(window_button_name).collect()
}

fn system_appearance_json(appearance: &Gtk4Appearance) -> serde_json::Value {
    let colors = match &appearance.colors {
        Some(colors) => serde_json::json!({
            "background": colors.background,
            "foreground": colors.foreground,
            "primary": colors.primary,
            "success": colors.success,
            "warning": colors.warning,
            "error": colors.error,
        }),
        None => serde_json::Value::Null,
    };
    serde_json::json!({
        "source": "gtk4",
        "present": appearance.present,
        "dark": appearance.dark,
        "button_layout": {
            "left": button_names(&appearance.buttons.left),
            "right": button_names(&appearance.buttons.right),
        },
        "colors": colors,
        "theme_name": appearance.theme_name,
        "font_name": appearance.font_name,
    })
}

fn insert_system_appearance(
    object: &mut serde_json::Map<String, serde_json::Value>,
    appearance: &Gtk4Appearance,
) {
    object.insert(
        "system_appearance".to_owned(),
        system_appearance_json(appearance),
    );
}

fn print_system_appearance(appearance: &Gtk4Appearance) {
    println!("source: gtk4");
    println!("present: {}", appearance.present);
    println!("dark: {}", appearance.dark);
    println!(
        "button_layout_left: {}",
        button_names(&appearance.buttons.left).join(", ")
    );
    println!(
        "button_layout_right: {}",
        button_names(&appearance.buttons.right).join(", ")
    );
    println!(
        "theme_name: {}",
        appearance.theme_name.as_deref().unwrap_or("none")
    );
    println!(
        "font_name: {}",
        appearance.font_name.as_deref().unwrap_or("none")
    );
    match &appearance.colors {
        Some(colors) => {
            println!("background: {}", colors.background);
            println!("foreground: {}", colors.foreground);
            println!("primary: {}", colors.primary);
            println!("success: {}", colors.success);
            println!("warning: {}", colors.warning);
            println!("error: {}", colors.error);
        }
        None => println!("colors: unavailable"),
    }
}

fn theming_command(command: ThemingCommand, settings_path: &Path) -> Result<ExitCode, CliError> {
    let detection = Detection::detect_with_settings(settings_path);
    require_system_config(&detection)?;
    if !detection.feature_enabled(Feature::Theming) {
        return Err(failure(format!(
            "theming is disabled in {} (features.theming is false)",
            detection.system_config_path().display()
        )));
    }
    require_component_available(ComponentArg::Ashell, &detection)?;
    match command {
        ThemingCommand::Status { config, json } => {
            let overrides = theming_overrides(config.as_deref());
            let status = theming::current_status_with(&overrides).map_err(failure)?;
            let appearance = current_system_appearance()?;
            if json {
                let mut value = serde_json::to_value(&status).map_err(invalid)?;
                let object = value
                    .as_object_mut()
                    .ok_or_else(|| invalid("theming status is not an object"))?;
                insert_system_appearance(object, &appearance);
                let rendered = serde_json::to_string_pretty(&value).map_err(invalid)?;
                println!("{rendered}");
            } else {
                print_theming_status(&status);
                print_system_appearance(&appearance);
            }
            Ok(ExitCode::SUCCESS)
        }
        ThemingCommand::Show { config, json } => {
            let overrides = theming_overrides(config.as_deref());
            let snapshot = theming::current_snapshot_with(&overrides).map_err(failure)?;
            let status = theming::current_status_with(&overrides).map_err(failure)?;
            let appearance = current_system_appearance()?;
            if json {
                let mut value = serde_json::to_value(&snapshot).map_err(invalid)?;
                let object = value
                    .as_object_mut()
                    .ok_or_else(|| invalid("theming snapshot is not an object"))?;
                let targets = serde_json::to_value(&status.targets).map_err(invalid)?;
                object.insert("targets".to_owned(), targets);
                object.insert(
                    "show_minimize".to_owned(),
                    serde_json::Value::Bool(status.show_minimize),
                );
                object.insert(
                    "show_maximize".to_owned(),
                    serde_json::Value::Bool(status.show_maximize),
                );
                object.insert(
                    "show_close".to_owned(),
                    serde_json::Value::Bool(status.show_close),
                );
                insert_system_appearance(object, &appearance);
                let rendered = serde_json::to_string_pretty(&value).map_err(invalid)?;
                println!("{rendered}");
            } else {
                print_theming_snapshot(&snapshot, &status);
                print_system_appearance(&appearance);
            }
            Ok(ExitCode::SUCCESS)
        }
        ThemingCommand::Apply {
            config,
            json,
            show_minimize,
            no_minimize,
            show_maximize,
            no_maximize,
            show_close,
            no_close,
        } => {
            let overrides = theming_overrides(config.as_deref());
            let status = theming::current_status_with(&overrides).map_err(failure)?;
            let mut buttons = status.window_buttons();
            if no_minimize {
                buttons.minimize = false;
            } else if let Some(value) = show_minimize {
                buttons.minimize = value;
            }
            if no_maximize {
                buttons.maximize = false;
            } else if let Some(value) = show_maximize {
                buttons.maximize = value;
            }
            if no_close {
                buttons.close = false;
            } else if let Some(value) = show_close {
                buttons.close = value;
            }
            let report =
                theming::apply_current_with_buttons(&overrides, buttons).map_err(failure)?;
            if json {
                let rendered = serde_json::to_string_pretty(&report).map_err(invalid)?;
                println!("{rendered}");
            } else {
                print_theming_report(&report);
                if report
                    .results
                    .iter()
                    .any(|result| result.target == theming::ThemingTarget::Niri)
                {
                    println!("{NIRI_THEMING_NOTICE}");
                }
                if report
                    .results
                    .iter()
                    .any(|result| result.target == theming::ThemingTarget::Raffi)
                {
                    println!("{RAFFI_THEMING_NOTICE}");
                }
                if report
                    .results
                    .iter()
                    .any(|result| result.target == theming::ThemingTarget::Veila)
                {
                    println!("{VEILA_THEMING_NOTICE}");
                }
            }
            let failed = report
                .results
                .iter()
                .filter(|result| result.outcome == ApplyOutcome::Failed)
                .count();
            if failed > 0 {
                eprintln!("dsctl: {failed} theming target(s) failed");
                Ok(ExitCode::from(1))
            } else {
                Ok(ExitCode::SUCCESS)
            }
        }
    }
}

fn print_theming_status(status: &ThemingStatus) {
    println!("available: {}", status.available);
    println!(
        "source: {}",
        status.source.map_or("none", theming::ThemeSource::as_str)
    );
    println!("show_minimize: {}", status.show_minimize);
    println!("show_maximize: {}", status.show_maximize);
    println!("show_close: {}", status.show_close);
    print_theming_targets(status);
}

fn print_theming_targets(status: &ThemingStatus) {
    for target in &status.targets {
        let availability = if target.available {
            "available"
        } else {
            "unavailable"
        };
        match &target.detail {
            Some(detail) => println!("{}: {availability} ({detail})", target.target.as_str()),
            None => println!("{}: {availability}", target.target.as_str()),
        }
    }
}

fn print_theming_snapshot(snapshot: &theming::ThemeSnapshot, status: &ThemingStatus) {
    let colors = &snapshot.colors;
    let fonts = &snapshot.fonts;
    println!("source: {}", snapshot.source.as_str());
    println!("name: {}", snapshot.name);
    println!("dark: {}", snapshot.dark);
    for (label, value) in [
        ("background", &colors.background),
        ("foreground", &colors.foreground),
        ("primary", &colors.primary),
        ("secondary", &colors.secondary),
        ("surface", &colors.surface),
        ("error", &colors.error),
        ("success", &colors.success),
        ("warning", &colors.warning),
        ("outline", &colors.outline),
        ("muted", &colors.muted),
    ] {
        println!("{label}: {value}");
    }
    println!("font_ui: {}", fonts.ui);
    println!("font_mono: {}", fonts.mono);
    println!("font_weight: {}", fonts.weight);
    println!("scale: {}", fonts.scale);
    if let Some(radius) = snapshot.corner_radius {
        println!("corner_radius: {radius}");
    }
    if !snapshot.workspace_colors.is_empty() {
        println!("workspace_colors: {}", snapshot.workspace_colors.join(", "));
    }
    if !snapshot.special_workspace_colors.is_empty() {
        println!(
            "special_workspace_colors: {}",
            snapshot.special_workspace_colors.join(", ")
        );
    }
    println!("show_minimize: {}", status.show_minimize);
    println!("show_maximize: {}", status.show_maximize);
    println!("show_close: {}", status.show_close);
    print_theming_targets(status);
}

fn print_theming_report(report: &ThemeApplyReport) {
    for result in &report.results {
        let outcome = match result.outcome {
            ApplyOutcome::Written => "written",
            ApplyOutcome::Skipped => "skipped",
            ApplyOutcome::Failed => "failed",
        };
        match &result.detail {
            Some(detail) => println!("{}: {outcome} ({detail})", result.target.as_str()),
            None => println!("{}: {outcome}", result.target.as_str()),
        }
    }
}

fn validate_component(
    component: ComponentArg,
    config: Option<&Path>,
    data: Option<&str>,
    settings_path: &Path,
) -> Result<ExitCode, CliError> {
    let detection = Detection::detect_with_settings(settings_path);
    require_component_available(component, &detection)?;
    let report = if let Some(data) = data {
        validate_bytes(component, data.as_bytes(), config, &detection).map_err(failure)?
    } else {
        let path = config_path(component, config)?;
        let source = read_existing_text(&path)?;
        validate_bytes(component, source.as_bytes(), Some(&path), &detection).map_err(failure)?
    };
    print_report(&report);
    match validation_outcome(&report) {
        ValidationOutcome::Valid => Ok(ExitCode::SUCCESS),
        ValidationOutcome::Rejected => Ok(ExitCode::from(1)),
        ValidationOutcome::Runtime => Err(validator_runtime_error(&report)),
    }
}

fn set_component(
    component: ComponentArg,
    path: &str,
    value: &str,
    config: Option<&Path>,
    overwrite: bool,
    settings_path: &Path,
) -> Result<ExitCode, CliError> {
    let detection = Detection::detect_with_settings(settings_path);
    require_component_available(component, &detection)?;
    print_app_theming_notice(component);
    let (config_path, original, source) = load_source(component, config)?;
    let proposed = match component {
        ComponentArg::Ashell
        | ComponentArg::Greetd
        | ComponentArg::Regreet
        | ComponentArg::LogNotify => {
            let mut document = source
                .parse::<DocumentMut>()
                .map_err(|error| failure(format!("cannot parse {config_path:?}: {error}")))?;
            let value = value
                .parse::<Value>()
                .map_err(|error| failure(format!("invalid TOML value: {error}")))?;
            let parts = path
                .split('.')
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>();
            if parts.is_empty() {
                return Err(failure("empty TOML path"));
            }
            set_path(document.as_table_mut(), false, &parts, value)?;
            let rendered = document.to_string();
            match component {
                ComponentArg::Ashell => reject_new_unknown_toml_paths::<AshellValues>(
                    &source, &rendered, "ashell", path,
                )?,
                ComponentArg::Greetd => reject_new_unknown_toml_paths::<GreetdValues>(
                    &source, &rendered, "greetd", path,
                )?,
                ComponentArg::Regreet => reject_new_unknown_toml_paths::<RegreetValues>(
                    &source, &rendered, "ReGreet", path,
                )?,
                ComponentArg::LogNotify => reject_new_unknown_toml_paths::<LogNotifyValues>(
                    &source,
                    &rendered,
                    "log-notify",
                    path,
                )?,
                _ => {}
            }
            rendered.into_bytes()
        }
        ComponentArg::Veila => {
            let config = VeilaConfig::parse(source).map_err(failure)?;
            let mut values = config.values().clone();
            set_veila_value(&mut values, path, value)?;
            veila::apply::apply(&config, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Niri => {
            let config = NiriConfig::parse(source).map_err(failure)?;
            let mut values = config.values().clone();
            set_niri_value(&mut values, path, value)?;
            niri::apply::apply_full(&config, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Stasis => {
            let config = StasisConfig::parse(source).map_err(failure)?;
            let mut values = config.values().clone();
            set_stasis_value(&mut values, path, value)?;
            stasis::apply::apply(&config, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Raffi => {
            if path.split('.').any(|part| {
                part.is_empty()
                    || part
                        .chars()
                        .any(|c| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-')))
            }) {
                return Err(failure("raffi path contains invalid characters"));
            }
            let config = parse_raffi_baseline(source.clone())?;
            if let Some(rest) = path.strip_prefix("addons.") {
                let name = rest
                    .strip_suffix(".enabled")
                    .ok_or_else(|| failure(format!("unsupported raffi path: {path}")))?;
                if !raffi::addons::ADDONS.contains(&name) {
                    return Err(failure(format!("unknown raffi addon: {name}")));
                }
                let enabled = value
                    .parse::<bool>()
                    .map_err(|_| failure("addon enabled needs true or false"))?;
                let rendered = raffi::addons::set_addon_enabled(config.source(), name, enabled)
                    .map_err(failure)?;
                RaffiConfig::parse(rendered.clone()).map_err(failure)?;
                rendered.into_bytes()
            } else {
                raffi::yaml::validate_raw_value(value).map_err(failure)?;
                let mut values = config.values().clone();
                set_raffi_value(&mut values, path, value)?;
                raffi::apply::apply(&config, &values)
                    .map_err(failure)?
                    .into_bytes()
            }
        }
    };
    apply_proposed(
        component,
        &config_path,
        &original,
        &proposed,
        overwrite,
        &detection,
    )
}

fn parse_greetd_baseline(source: String) -> Result<GreetdConfig, CliError> {
    if source.trim().is_empty() {
        GreetdConfig::parse_unvalidated(source).map_err(failure)
    } else {
        GreetdConfig::parse(source).map_err(failure)
    }
}

fn parse_regreet_baseline(source: String) -> Result<RegreetConfig, CliError> {
    if source.trim().is_empty() {
        RegreetConfig::parse_unvalidated(source).map_err(failure)
    } else {
        RegreetConfig::parse(source).map_err(failure)
    }
}

fn parse_raffi_baseline(source: String) -> Result<RaffiConfig, CliError> {
    if source.trim().is_empty() {
        RaffiConfig::parse("general:\n").map_err(failure)
    } else {
        RaffiConfig::parse(source).map_err(failure)
    }
}

fn toml_ignored_paths<T>(source: &str, label: &str) -> Result<Vec<String>, CliError>
where
    T: serde::de::DeserializeOwned,
{
    let de = toml::Deserializer::parse(source)
        .map_err(|error| failure(format!("invalid {label} config: {error}")))?;
    let mut ignored = Vec::new();
    let parsed: Result<T, _> = serde_ignored::deserialize(de, |ignored_path| {
        ignored.push(clean_ignored_path(&ignored_path.to_string()));
    });
    parsed.map_err(|error| failure(format!("invalid {label} config: {error}")))?;
    Ok(ignored)
}

fn reject_new_unknown_toml_paths<T>(
    source: &str,
    proposed: &str,
    label: &str,
    path: &str,
) -> Result<(), CliError>
where
    T: serde::de::DeserializeOwned,
{
    let before = toml_ignored_paths::<T>(source, label)?;
    let after = toml_ignored_paths::<T>(proposed, label)?;
    let requested = path
        .split('.')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(".");
    // Existing ignored keys are allowed only when untouched: reject edits that
    // target an ignored key, its child, or a parent table that owns it.
    for unknown in before.iter().chain(after.iter()) {
        if unknown.is_empty() {
            continue;
        }
        if unknown == &requested
            || requested.starts_with(&format!("{unknown}."))
            || unknown.starts_with(&format!("{requested}."))
        {
            return Err(failure(format!(
                "unsupported {label} path: {path} (unknown {unknown})"
            )));
        }
    }
    for unknown in after {
        if unknown.is_empty() || before.iter().any(|existing| existing == &unknown) {
            continue;
        }
        return Err(failure(format!(
            "unsupported {label} path: {path} (unknown {unknown})"
        )));
    }
    Ok(())
}

fn set_raffi_value(values: &mut RaffiValues, path: &str, value: &str) -> Result<(), CliError> {
    let boolean = || {
        value
            .parse::<bool>()
            .map_err(|_| failure(format!("{path} needs true or false")))
    };
    let integer = || {
        value
            .parse::<u64>()
            .map_err(|_| failure(format!("{path} needs a positive integer")))
    };
    let number = || {
        value
            .parse::<f64>()
            .map_err(|_| failure(format!("{path} needs a number")))
    };
    let text = || {
        let text = value.trim().trim_matches('"');
        (!text.is_empty() && !text.eq_ignore_ascii_case("null")).then(|| text.to_owned())
    };
    let list = || raffi::yaml::parse_string_list(value).map_err(failure);
    if let Some(key) = path.strip_prefix("general.theme_colors.") {
        let colors = values
            .general
            .theme_colors
            .get_or_insert_with(Default::default);
        match key {
            "bg_base" => colors.bg_base = text(),
            "bg_input" => colors.bg_input = text(),
            "accent" => colors.accent = text(),
            "accent_hover" => colors.accent_hover = text(),
            "text_main" => colors.text_main = text(),
            "text_muted" => colors.text_muted = text(),
            "selection_bg" => colors.selection_bg = text(),
            "border" => colors.border = text(),
            _ => return Err(failure(format!("unsupported raffi path: {path}"))),
        }
        return Ok(());
    }
    if let Some(key) = path.strip_prefix("general.preview.") {
        if let Some(color_key) = key.strip_prefix("colors.") {
            let preview = values.general.preview.get_or_insert_with(Default::default);
            let colors = preview.colors.get_or_insert_with(Default::default);
            match color_key {
                "bg" => colors.bg = text(),
                "bg_block" => colors.bg_block = text(),
                "text_main" => colors.text_main = text(),
                "text_muted" => colors.text_muted = text(),
                "accent" => colors.accent = text(),
                "border" => colors.border = text(),
                _ => return Err(failure(format!("unsupported raffi path: {path}"))),
            }
            return Ok(());
        }
        let preview = values.general.preview.get_or_insert_with(Default::default);
        match key {
            "font_size" => preview.font_size = Some(integer()?),
            "font_family" => preview.font_family = text(),
            "mono_font_family" => preview.mono_font_family = text(),
            "width_percent" => preview.width_percent = Some(number()?),
            _ => return Err(failure(format!("unsupported raffi path: {path}"))),
        }
        return Ok(());
    }
    if let Some(key) = path.strip_prefix("general.main_view.") {
        let view = values
            .general
            .main_view
            .get_or_insert_with(Default::default);
        match key {
            "entries" => view.entries = list()?,
            "exclude" => view.exclude = list()?,
            _ => return Err(failure(format!("unsupported raffi path: {path}"))),
        }
        return Ok(());
    }
    let key = path.strip_prefix("general.").unwrap_or(path);
    let general = &mut values.general;
    match key {
        "theme" => general.theme = text(),
        "font_size" => general.font_size = Some(integer()?),
        "font_family" => general.font_family = text(),
        "window_width" => general.window_width = Some(integer()?),
        "window_height" => general.window_height = Some(integer()?),
        "padding" => general.padding = Some(integer()?),
        "opacity" => general.opacity = Some(number()?),
        "show_preview" => general.show_preview = Some(boolean()?),
        "close_on_action" => general.close_on_action = Some(boolean()?),
        "launch" => general.launch = text(),
        "raise_running" => general.raise_running = Some(boolean()?),
        "max_history" => general.max_history = Some(integer()?),
        "sort_mode" => general.sort_mode = text(),
        "ui_type" => general.ui_type = text(),
        "default_script_shell" => general.default_script_shell = text(),
        "no_icons" => general.no_icons = Some(boolean()?),
        "blur" => general.blur = Some(boolean()?),
        "renderer" => general.renderer = text(),
        "main_view_chips" => general.main_view_chips = text(),
        "clipboard_history" => general.clipboard_history = text(),
        "show_tips" => general.show_tips = Some(boolean()?),
        "vim_mode" => general.vim_mode = Some(boolean()?),
        "fallbacks" => general.fallbacks = list()?,
        "terminal_classes" => general.terminal_classes = list()?,
        _ => return Err(failure(format!("unsupported raffi path: {path}"))),
    }
    Ok(())
}

fn stasis_bool(value: &str, path: &str) -> Result<bool, CliError> {
    value
        .parse::<bool>()
        .map_err(|_| failure(format!("{path} needs true or false")))
}

fn stasis_integer(value: &str, path: &str) -> Result<u64, CliError> {
    value
        .parse::<u64>()
        .map_err(|_| failure(format!("{path} needs a positive integer")))
}

fn stasis_text(value: &str) -> Option<String> {
    let text = value.trim().trim_matches('"');
    (!text.is_empty() && !text.eq_ignore_ascii_case("none")).then(|| text.to_owned())
}

fn stasis_patterns(value: &str, path: &str) -> Result<Option<Vec<StasisPattern>>, CliError> {
    if value.trim().eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    serde_json::from_str::<Vec<StasisPattern>>(value.trim())
        .map(Some)
        .map_err(|_| failure(format!("{path} needs a JSON array of strings")))
}

fn set_stasis_action(
    list: &mut Vec<StasisAction>,
    action_name: &str,
    field: &str,
    value: &str,
    path: &str,
) -> Result<(), CliError> {
    if !valid_action_name(action_name) {
        return Err(failure(format!(
            "invalid Stasis action name: {action_name}"
        )));
    }
    let action = if let Some(index) = list.iter().position(|action| action.name == action_name) {
        &mut list[index]
    } else {
        list.push(StasisAction {
            name: action_name.to_owned(),
            ..StasisAction::default()
        });
        list.last_mut()
            .ok_or_else(|| failure("cannot create Stasis action"))?
    };
    match field {
        "timeout" => action.timeout = Some(stasis_integer(value, path)?),
        "command" => action.command = stasis_text(value),
        "resume_command" => action.resume_command = stasis_text(value),
        "notification" => action.notification = stasis_text(value),
        "notification_icon" => action.notification_icon = stasis_text(value),
        "notify_seconds_before" => {
            action.notify_seconds_before = Some(stasis_integer(value, path)?);
        }
        _ => return Err(failure(format!("unsupported stasis action field: {field}"))),
    }
    Ok(())
}

fn set_stasis_section(
    section: &mut StasisDefaults,
    path: &str,
    value: &str,
) -> Result<(), CliError> {
    if path.contains('.') {
        let parts: Vec<&str> = path.split('.').collect();
        let (chassis, action_name, field) = match parts.as_slice() {
            [action, field] => (None, *action, *field),
            ["ac", action, field] => (Some("ac"), *action, *field),
            ["battery", action, field] => (Some("battery"), *action, *field),
            _ => return Err(failure(format!("unsupported stasis path: {path}"))),
        };
        let list = match chassis {
            Some("ac") => section.ac.get_or_insert_with(Vec::new),
            Some("battery") => section.battery.get_or_insert_with(Vec::new),
            _ => &mut section.actions,
        };
        return set_stasis_action(list, action_name, field, value, path);
    }
    let boolean = || stasis_bool(value, path);
    let integer = || stasis_integer(value, path);
    let text = || stasis_text(value);
    match path {
        "enable_loginctl_integration" => {
            section.enable_loginctl_integration = Some(boolean()?);
        }
        "enable_dbus_inhibit" => section.enable_dbus_inhibit = Some(boolean()?),
        "pre_suspend_command" => section.pre_suspend_command = text(),
        "prepare_sleep_command" => section.prepare_sleep_command = text(),
        "notification_icon" => section.notification_icon = text(),
        "monitor_gamepad" => section.monitor_gamepad = Some(boolean()?),
        "monitor_games" => section.monitor_games = Some(boolean()?),
        "pause_on_lid_close" => section.pause_on_lid_close = Some(boolean()?),
        "monitor_media" => section.monitor_media = Some(boolean()?),
        "ignore_remote_media" => section.ignore_remote_media = Some(boolean()?),
        "debounce_seconds" => section.debounce_seconds = Some(integer()?),
        "lid_close_action" => section.lid_close_action = text(),
        "lid_open_action" => section.lid_open_action = text(),
        "notify_on_unpause" => section.notify_on_unpause = Some(boolean()?),
        "notify_before_action" => section.notify_before_action = Some(boolean()?),
        "low_power_when_idle" => section.low_power_when_idle = Some(boolean()?),
        "low_power_when_idle_timeout" => {
            section.low_power_when_idle_timeout = Some(integer()?);
        }
        "game_blacklist" => section.game_blacklist = stasis_patterns(value, path)?,
        "extra_games" => section.extra_games = stasis_patterns(value, path)?,
        "media_blacklist" => section.media_blacklist = stasis_patterns(value, path)?,
        "inhibit_apps" => section.inhibit_apps = stasis_patterns(value, path)?,
        "suspend_inhibit_apps" => {
            section.suspend_inhibit_apps = stasis_patterns(value, path)?;
        }
        "suspend_inhibit_media" => {
            section.suspend_inhibit_media = stasis_patterns(value, path)?;
        }
        _ => return Err(failure(format!("unsupported stasis path: {path}"))),
    }
    Ok(())
}

fn set_stasis_value(values: &mut StasisValues, path: &str, value: &str) -> Result<(), CliError> {
    if let Some(rest) = path.strip_prefix("profiles.") {
        let (name, field) = rest
            .split_once('.')
            .ok_or_else(|| failure("profile path needs a field"))?;
        if !valid_profile_name(name) {
            return Err(failure(format!("invalid Stasis profile name: {name}")));
        }
        let profile = values.profiles.entry(name.to_owned()).or_default();
        if field == "mode" {
            let mode = value.trim().trim_matches('"').to_ascii_lowercase();
            if mode != "overlay" && mode != "fresh" {
                return Err(failure("profile mode needs overlay or fresh"));
            }
            profile.mode = Some(mode);
            return Ok(());
        }
        return set_stasis_section(&mut profile.values, field, value);
    }
    let key = path.strip_prefix("default.").unwrap_or(path);
    set_stasis_section(&mut values.default, key, value)
}

fn set_veila_value(values: &mut VeilaValues, path: &str, value: &str) -> Result<(), CliError> {
    let segments: Vec<&str> = path.split('.').collect();
    if segments.is_empty()
        || segments.iter().any(|segment| {
            segment.is_empty()
                || !segment
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_')
        })
    {
        return Err(failure(format!("unsupported veila path: {path}")));
    }
    let parsed = parse_veila_value(value, path)?;
    let patch = veila_patch(&segments, parsed.clone());
    validate_veila_patch(&patch, path)?;
    let mut root = serde_json::to_value(&*values)
        .map_err(|error| failure(format!("cannot serialize Veila values: {error}")))?;
    set_json_typed_path(&mut root, &segments, parsed.clone(), path)?;
    let updated: VeilaValues = serde_json::from_value(root)
        .map_err(|error| failure(format!("invalid Veila value for {path}: {error}")))?;
    if parsed != serde_json::Value::Null {
        let updated_value = serde_json::to_value(&updated)
            .map_err(|error| failure(format!("cannot serialize Veila values: {error}")))?;
        if !json_path_exists(&updated_value, &segments) {
            return Err(failure(format!("unsupported veila path: {path}")));
        }
    }
    *values = updated;
    Ok(())
}

fn json_path_exists(value: &serde_json::Value, segments: &[&str]) -> bool {
    let mut current = value;
    for segment in segments {
        let next = current.get(*segment).or_else(|| {
            segment
                .parse::<usize>()
                .ok()
                .and_then(|index| current.get(index))
        });
        let Some(next) = next else {
            return false;
        };
        current = next;
    }
    !current.is_null()
}

fn parse_veila_value(value: &str, path: &str) -> Result<serde_json::Value, CliError> {
    let table: toml::Table = toml::from_str(&format!("value = {value}"))
        .map_err(|error| failure(format!("invalid TOML value: {error}")))?;
    let toml_value = table
        .get("value")
        .ok_or_else(|| failure("invalid TOML value"))?;
    validate_veila_toml(toml_value, path)?;
    serde_json::to_value(toml_value)
        .map_err(|error| failure(format!("invalid Veila value for {path}: {error}")))
}

fn validate_veila_toml(value: &toml::Value, path: &str) -> Result<(), CliError> {
    match value {
        toml::Value::String(text) => {
            if text.chars().any(char::is_control) {
                return Err(failure(format!(
                    "Veila value for {path} cannot contain control characters"
                )));
            }
        }
        toml::Value::Float(number) if !number.is_finite() => {
            return Err(failure(format!("Veila value for {path} must be finite")));
        }
        toml::Value::Array(items) => {
            for item in items {
                validate_veila_toml(item, path)?;
            }
        }
        toml::Value::Table(table) => {
            for (key, item) in table {
                if key.chars().any(char::is_control) {
                    return Err(failure(format!(
                        "Veila value for {path} cannot contain control characters"
                    )));
                }
                validate_veila_toml(item, path)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn veila_patch(segments: &[&str], value: serde_json::Value) -> serde_json::Value {
    segments.iter().rev().fold(value, |value, segment| {
        let mut map = serde_json::Map::new();
        map.insert((*segment).to_owned(), value);
        serde_json::Value::Object(map)
    })
}

fn validate_veila_patch(patch: &serde_json::Value, path: &str) -> Result<(), CliError> {
    let text = serde_json::to_string(patch)
        .map_err(|error| failure(format!("invalid Veila value for {path}: {error}")))?;
    let mut ignored: Option<String> = None;
    let parsed: Result<VeilaValues, _> = serde_ignored::deserialize(
        &mut serde_json::Deserializer::from_str(&text),
        |ignored_path| {
            if ignored.is_none() {
                ignored = Some(ignored_path.to_string());
            }
        },
    );
    parsed.map_err(|error| failure(format!("invalid Veila value for {path}: {error}")))?;
    if let Some(ignored) = ignored {
        return Err(failure(format!(
            "unsupported veila path: {path} (unknown {ignored})"
        )));
    }
    Ok(())
}

fn set_json_typed_path(
    root: &mut serde_json::Value,
    segments: &[&str],
    value: serde_json::Value,
    path: &str,
) -> Result<(), CliError> {
    let (last, parents) = segments
        .split_last()
        .ok_or_else(|| failure("empty Veila path"))?;
    let mut current = root;
    for segment in parents {
        let object = current
            .as_object_mut()
            .ok_or_else(|| failure(format!("unsupported veila path: {path}")))?;
        let entry = object
            .entry((*segment).to_owned())
            .or_insert(serde_json::Value::Null);
        if entry.is_null() {
            *entry = serde_json::Value::Object(serde_json::Map::new());
        }
        current = entry;
    }
    let object = current
        .as_object_mut()
        .ok_or_else(|| failure(format!("unsupported veila path: {path}")))?;
    object.insert((*last).to_owned(), value);
    Ok(())
}

fn set_niri_value(values: &mut NiriValues, path: &str, value: &str) -> Result<(), CliError> {
    let string = || value.trim_matches('"').to_owned();
    let number = || {
        value
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .ok_or_else(|| failure(format!("{path} needs a finite number")))
    };
    let integer = || {
        value
            .parse::<u32>()
            .map_err(|_| failure(format!("{path} needs a positive integer")))
    };
    let boolean = || {
        value
            .parse::<bool>()
            .map_err(|_| failure(format!("{path} needs true or false")))
    };
    if let Some(flag) = path.strip_prefix("debug.") {
        match flag {
            "preview-render" => values.debug.preview_render = Some(string()),
            "render-drm-device" => values.debug.render_drm_device = Some(string()),
            "ignore-drm-device" => {
                values.debug.ignored_drm_devices = value
                    .split(',')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            _ => {
                if !values.debug.set(flag, boolean()?) {
                    return Err(failure(format!("unsupported niri path: {path}")));
                }
            }
        }
        return Ok(());
    }
    if let Some(rest) = path.strip_prefix("layout.") {
        let mut part = values.layout_part();
        part.set_path(rest, value)
            .map_err(|message| failure(format!("layout.{rest}: {message}")))?;
        values.set_layout_part(part);
        return Ok(());
    }
    if let Some(rest) = path
        .strip_prefix("outputs.")
        .or_else(|| path.strip_prefix("output."))
        && let Some((name, layout_path)) = rest.split_once(".layout.")
    {
        let output = values
            .outputs
            .iter_mut()
            .find(|output| output.name == name)
            .ok_or_else(|| failure(format!("output {name} not found")))?;
        let part = output.layout.get_or_insert_with(Default::default);
        part.set_path(layout_path, value)
            .map_err(|message| failure(format!("{path}: {message}")))?;
        return Ok(());
    }
    if let Some(rest) = path
        .strip_prefix("workspaces.")
        .or_else(|| path.strip_prefix("workspace."))
        && let Some((name, layout_path)) = rest.split_once(".layout.")
    {
        if niri::NiriLayoutPart::is_workspace_forbidden_path(layout_path) {
            return Err(failure(format!(
                "{path}: workspace layout does not allow {layout_path}"
            )));
        }
        let workspace = values
            .workspaces
            .iter_mut()
            .find(|workspace| workspace.name == name)
            .ok_or_else(|| failure(format!("workspace {name} not found")))?;
        let part = workspace.layout.get_or_insert_with(Default::default);
        part.set_path(layout_path, value)
            .map_err(|message| failure(format!("{path}: {message}")))?;
        return Ok(());
    }
    if let Some(rest) = path.strip_prefix("animations.")
        && let Some((group, field)) = rest.split_once('.')
    {
        let curve = || niri::normalize_curve(value).map_err(failure);
        match group {
            "window-open" => {
                match field {
                    "off" => values.animations_window_open_off = Some(boolean()?),
                    "duration-ms" => values.animations_window_open_ms = Some(integer()?),
                    "curve" => values.animations_window_open_curve = Some(curve()?),
                    "spring" => {
                        clear_spring_value(value, path)?;
                        values.animations_window_open_spring = None;
                    }
                    "spring.damping-ratio" | "damping-ratio" => {
                        values.animations_window_open_ms = None;
                        values.animations_window_open_curve = None;
                        values
                            .animations_window_open_spring
                            .get_or_insert_with(niri::NiriSpring::template)
                            .damping_ratio = Some(number()?);
                    }
                    "spring.stiffness" | "stiffness" => {
                        values.animations_window_open_ms = None;
                        values.animations_window_open_curve = None;
                        values
                            .animations_window_open_spring
                            .get_or_insert_with(niri::NiriSpring::template)
                            .stiffness = Some(integer()?);
                    }
                    "spring.epsilon" | "epsilon" => {
                        values.animations_window_open_ms = None;
                        values.animations_window_open_curve = None;
                        values
                            .animations_window_open_spring
                            .get_or_insert_with(niri::NiriSpring::template)
                            .epsilon = Some(number()?);
                    }
                    "custom-shader" => {
                        let text = string();
                        values.animations_window_open_custom_shader =
                            (!text.is_empty()).then_some(text);
                    }
                    _ => return Err(failure(format!("unsupported niri path: {path}"))),
                }
                return Ok(());
            }
            "window-close" => {
                match field {
                    "off" => values.animations_window_close_off = Some(boolean()?),
                    "duration-ms" => values.animations_window_close_ms = Some(integer()?),
                    "curve" => values.animations_window_close_curve = Some(curve()?),
                    "spring" => {
                        clear_spring_value(value, path)?;
                        values.animations_window_close_spring = None;
                    }
                    "spring.damping-ratio" | "damping-ratio" => {
                        values.animations_window_close_ms = None;
                        values.animations_window_close_curve = None;
                        values
                            .animations_window_close_spring
                            .get_or_insert_with(niri::NiriSpring::template)
                            .damping_ratio = Some(number()?);
                    }
                    "spring.stiffness" | "stiffness" => {
                        values.animations_window_close_ms = None;
                        values.animations_window_close_curve = None;
                        values
                            .animations_window_close_spring
                            .get_or_insert_with(niri::NiriSpring::template)
                            .stiffness = Some(integer()?);
                    }
                    "spring.epsilon" | "epsilon" => {
                        values.animations_window_close_ms = None;
                        values.animations_window_close_curve = None;
                        values
                            .animations_window_close_spring
                            .get_or_insert_with(niri::NiriSpring::template)
                            .epsilon = Some(number()?);
                    }
                    "custom-shader" => {
                        let text = string();
                        values.animations_window_close_custom_shader =
                            (!text.is_empty()).then_some(text);
                    }
                    _ => return Err(failure(format!("unsupported niri path: {path}"))),
                }
                return Ok(());
            }
            _ => {
                let Some(animation) = niri_animation_mut(values, group) else {
                    return Err(failure(format!("unsupported niri path: {path}")));
                };
                match field {
                    "off" => animation.off = Some(boolean()?),
                    "duration-ms" => animation.duration_ms = Some(integer()?),
                    "curve" => animation.curve = Some(curve()?),
                    "spring" => {
                        clear_spring_value(value, path)?;
                        animation.spring = None;
                    }
                    "spring.damping-ratio" | "damping-ratio" => {
                        animation.duration_ms = None;
                        animation.curve = None;
                        animation
                            .spring
                            .get_or_insert_with(niri::NiriSpring::template)
                            .damping_ratio = Some(number()?);
                    }
                    "spring.stiffness" | "stiffness" => {
                        animation.duration_ms = None;
                        animation.curve = None;
                        animation
                            .spring
                            .get_or_insert_with(niri::NiriSpring::template)
                            .stiffness = Some(integer()?);
                    }
                    "spring.epsilon" | "epsilon" => {
                        animation.duration_ms = None;
                        animation.curve = None;
                        animation
                            .spring
                            .get_or_insert_with(niri::NiriSpring::template)
                            .epsilon = Some(number()?);
                    }
                    "custom-shader" if group == "window-resize" => {
                        let text = string();
                        animation.custom_shader = (!text.is_empty()).then_some(text);
                    }
                    _ => return Err(failure(format!("unsupported niri path: {path}"))),
                }
                return Ok(());
            }
        }
    }

    match path {
        "animations.off" => {
            let off = boolean()?;
            values.animations_off = Some(off);
            if off {
                values.animations_on = None;
            }
        }
        "animations.on" => {
            let on = boolean()?;
            values.animations_on = Some(on);
            if on {
                values.animations_off = None;
            }
        }
        "animations.slowdown" => values.animations_slowdown = Some(number()?),
        "input.keyboard.xkb.layout" => values.keyboard_layout = Some(string()),
        "input.keyboard.xkb.rules" => values.keyboard_xkb_rules = Some(string()),
        "input.keyboard.xkb.model" => values.keyboard_xkb_model = Some(string()),
        "input.keyboard.xkb.variant" => values.keyboard_xkb_variant = Some(string()),
        "input.keyboard.xkb.options" => values.keyboard_xkb_options = Some(string()),
        "input.keyboard.xkb.file" => values.keyboard_xkb_file = Some(string()),
        "input.keyboard.repeat-delay" => values.keyboard_repeat_delay = Some(integer()?),
        "input.keyboard.repeat-rate" => values.keyboard_repeat_rate = Some(integer()?),
        "input.keyboard.track-layout" => values.keyboard_track_layout = Some(string()),
        "input.keyboard.numlock" => values.keyboard_numlock = Some(boolean()?),
        "input.touchpad.tap" => values.touchpad_tap = Some(boolean()?),
        "input.touchpad.natural-scroll" => values.touchpad_natural_scroll = Some(boolean()?),
        "input.touchpad.dwt" => values.touchpad_dwt = Some(boolean()?),
        "input.touchpad.off" => values.touchpad_off = Some(boolean()?),
        "input.touchpad.drag" => values.touchpad_drag = Some(boolean()?),
        "input.touchpad.drag-lock" => values.touchpad_drag_lock = Some(boolean()?),
        "input.touchpad.dwtp" => values.touchpad_dwtp = Some(boolean()?),
        "input.touchpad.click-method" => values.touchpad_click_method = Some(string()),
        "input.touchpad.scroll-method" => values.touchpad_scroll_method = Some(string()),
        "input.touchpad.scroll-button" => values.touchpad_scroll_button = Some(integer()?),
        "input.touchpad.scroll-button-lock" => {
            values.touchpad_scroll_button_lock = Some(boolean()?);
        }
        "input.touchpad.tap-button-map" => values.touchpad_tap_button_map = Some(string()),
        "input.touchpad.left-handed" => values.touchpad_left_handed = Some(boolean()?),
        "input.touchpad.disabled-on-external-mouse" => {
            values.touchpad_disabled_on_external_mouse = Some(boolean()?);
        }
        "input.touchpad.middle-emulation" => values.touchpad_middle_emulation = Some(boolean()?),
        "input.touchpad.scroll-factor" => values.touchpad_scroll_factor = Some(number()?),
        "input.touchpad.accel-speed" => values.touchpad_accel_speed = Some(number()?),
        "input.touchpad.accel-profile" => values.touchpad_accel_profile = Some(string()),
        "input.mouse.accel-speed" => values.mouse_accel_speed = Some(number()?),
        "input.mouse.accel-profile" => values.mouse_accel_profile = Some(string()),
        "input.mouse.natural-scroll" => values.mouse_natural_scroll = Some(boolean()?),
        "input.mouse.off" => values.mouse_off = Some(boolean()?),
        "input.mouse.scroll-method" => values.mouse_scroll_method = Some(string()),
        "input.mouse.scroll-button" => values.mouse_scroll_button = Some(integer()?),
        "input.mouse.scroll-button-lock" => values.mouse_scroll_button_lock = Some(boolean()?),
        "input.mouse.left-handed" => values.mouse_left_handed = Some(boolean()?),
        "input.mouse.middle-emulation" => values.mouse_middle_emulation = Some(boolean()?),
        "input.mouse.scroll-factor" => values.mouse_scroll_factor = Some(number()?),
        "input.focus-follows-mouse" => values.input_focus_follows_mouse = Some(boolean()?),
        "input.focus-follows-mouse.max-scroll-amount" => {
            values.input_focus_follows_mouse_max_scroll_amount = Some(string());
        }
        "input.warp-mouse-to-focus" => values.input_warp_mouse_to_focus = Some(boolean()?),
        "input.warp-mouse-to-focus.mode" => {
            values.input_warp_mouse_to_focus_mode = Some(string());
        }
        "input.trackball.off" => values.input_trackball.off = Some(boolean()?),
        "input.trackball.natural-scroll" => {
            values.input_trackball.natural_scroll = Some(boolean()?);
        }
        "input.trackball.accel-speed" => values.input_trackball.accel_speed = Some(number()?),
        "input.trackball.accel-profile" => values.input_trackball.accel_profile = Some(string()),
        "input.trackball.scroll-method" => values.input_trackball.scroll_method = Some(string()),
        "input.trackball.scroll-button" => {
            values.input_trackball.scroll_button = Some(integer()?);
        }
        "input.trackball.scroll-button-lock" => {
            values.input_trackball.scroll_button_lock = Some(boolean()?);
        }
        "input.trackball.left-handed" => values.input_trackball.left_handed = Some(boolean()?),
        "input.trackball.middle-emulation" => {
            values.input_trackball.middle_emulation = Some(boolean()?);
        }
        "input.tablet.off" => values.input_tablet.off = Some(boolean()?),
        "input.tablet.map-to-output" => values.input_tablet.map_to_output = Some(string()),
        "input.tablet.left-handed" => values.input_tablet.left_handed = Some(boolean()?),
        "input.tablet.calibration-matrix" => {
            values.input_tablet.calibration_matrix = Some(parse_calibration_matrix(value)?);
        }
        "input.touch.off" => values.input_touch.off = Some(boolean()?),
        "input.touch.map-to-output" => values.input_touch.map_to_output = Some(string()),
        "input.touch.calibration-matrix" => {
            values.input_touch.calibration_matrix = Some(parse_calibration_matrix(value)?);
        }
        "cursor.xcursor-size" => values.cursor_size = Some(integer()?),
        "cursor.xcursor-theme" => values.cursor_theme = Some(string()),
        "cursor.hide-when-typing" => values.cursor_hide_when_typing = Some(boolean()?),
        "cursor.hide-after-inactive-ms" => {
            values.cursor_hide_after_inactive_ms = Some(integer()?);
        }
        "screenshot-path" => values.screenshot_path = Some(string()),
        "overview.zoom" => values.overview_zoom = Some(number()?),
        "overview.backdrop-color" => values.overview_backdrop_color = Some(string()),
        "overview.workspace-shadow.off" => {
            values
                .overview_workspace_shadow
                .get_or_insert_with(Default::default)
                .off = Some(boolean()?);
        }
        "overview.workspace-shadow.on" => {
            values
                .overview_workspace_shadow
                .get_or_insert_with(Default::default)
                .on = Some(boolean()?);
        }
        "overview.workspace-shadow.offset.x" => {
            values
                .overview_workspace_shadow
                .get_or_insert_with(Default::default)
                .offset
                .get_or_insert_with(Default::default)
                .x = Some(number()?);
        }
        "overview.workspace-shadow.offset.y" => {
            values
                .overview_workspace_shadow
                .get_or_insert_with(Default::default)
                .offset
                .get_or_insert_with(Default::default)
                .y = Some(number()?);
        }
        "overview.workspace-shadow.softness" => {
            values
                .overview_workspace_shadow
                .get_or_insert_with(Default::default)
                .softness = Some(number()?);
        }
        "overview.workspace-shadow.spread" => {
            values
                .overview_workspace_shadow
                .get_or_insert_with(Default::default)
                .spread = Some(number()?);
        }
        "overview.workspace-shadow.color" => {
            values
                .overview_workspace_shadow
                .get_or_insert_with(Default::default)
                .color = Some(string());
        }
        "xwayland-satellite.off" => values.xwayland_satellite_off = Some(boolean()?),
        "xwayland-satellite.on" => values.xwayland_satellite_on = Some(boolean()?),
        "xwayland-satellite.path" => values.xwayland_satellite_path = Some(string()),
        "switch-events.lid-open" => {
            values.switch_events.lid_open = Some(niri::split_argv(value));
        }
        "switch-events.lid-close" => {
            values.switch_events.lid_close = Some(niri::split_argv(value));
        }
        "switch-events.tablet-mode-on" => {
            values.switch_events.tablet_mode_on = Some(niri::split_argv(value));
        }
        "switch-events.tablet-mode-off" => {
            values.switch_events.tablet_mode_off = Some(niri::split_argv(value));
        }
        "recent-windows.off" => {
            let off = boolean()?;
            values.recent_windows_off = Some(off);
            if off {
                values.recent_windows_on = None;
            }
        }
        "recent-windows.on" => {
            let on = boolean()?;
            values.recent_windows_on = Some(on);
            if on {
                values.recent_windows_off = None;
            }
        }
        "recent-windows.debounce-ms" => values.recent_windows_debounce_ms = Some(integer()?),
        "recent-windows.open-delay-ms" => values.recent_windows_open_delay_ms = Some(integer()?),
        "recent-windows.highlight.active-color" => {
            values.recent_windows_highlight_active_color = Some(string());
        }
        "recent-windows.highlight.urgent-color" => {
            values.recent_windows_highlight_urgent_color = Some(string());
        }
        "recent-windows.highlight.padding" => {
            values.recent_windows_highlight_padding = Some(number()?);
        }
        "recent-windows.highlight.corner-radius" => {
            values.recent_windows_highlight_corner_radius = Some(number()?);
        }
        "recent-windows.previews.max-height" => {
            values.recent_windows_previews_max_height = Some(number()?);
        }
        "recent-windows.previews.max-scale" => {
            values.recent_windows_previews_max_scale = Some(number()?);
        }
        "clipboard.disable-primary" => values.clipboard_disable_primary = Some(boolean()?),
        "input.disable-power-key-handling" => values.input_disable_power_key = Some(boolean()?),
        "input.workspace-auto-back-and-forth" => {
            values.input_workspace_back_and_forth = Some(boolean()?);
        }
        "input.mod-key" => values.input_mod_key = Some(string()),
        "input.mod-key-nested" => values.input_mod_key_nested = Some(string()),
        "input.trackpoint.off" => values.input_trackpoint.off = Some(boolean()?),
        "input.trackpoint.natural-scroll" => {
            values.input_trackpoint.natural_scroll = Some(boolean()?);
        }
        "input.trackpoint.accel-speed" => values.input_trackpoint.accel_speed = Some(number()?),
        "input.trackpoint.accel-profile" => values.input_trackpoint.accel_profile = Some(string()),
        "input.trackpoint.scroll-method" => values.input_trackpoint.scroll_method = Some(string()),
        "input.trackpoint.scroll-button" => {
            values.input_trackpoint.scroll_button = Some(integer()?);
        }
        "input.trackpoint.scroll-button-lock" => {
            values.input_trackpoint.scroll_button_lock = Some(boolean()?);
        }
        "input.trackpoint.left-handed" => values.input_trackpoint.left_handed = Some(boolean()?),
        "input.trackpoint.middle-emulation" => {
            values.input_trackpoint.middle_emulation = Some(boolean()?);
        }
        "hotkey-overlay.skip-at-startup" => {
            values.hotkey_overlay_skip_at_startup = Some(boolean()?);
        }
        "hotkey-overlay.hide-not-bound" => {
            values.hotkey_overlay_hide_not_bound = Some(boolean()?);
        }
        "gestures.hot-corners" => {
            values.gestures.hot_corners = value
                .split(',')
                .map(str::trim)
                .filter(|corner| !corner.is_empty())
                .map(str::to_owned)
                .collect();
        }
        "gestures.hot-corners.off" => values.gestures.hot_corners_off = boolean()?,
        "gestures.dnd-edge-view-scroll.trigger-width" => {
            values.gestures.dnd_edge_view_scroll.trigger_width = Some(number()?);
        }
        "gestures.dnd-edge-view-scroll.trigger-height" => {
            values.gestures.dnd_edge_view_scroll.trigger_height = Some(number()?);
        }
        "gestures.dnd-edge-view-scroll.delay-ms" => {
            values.gestures.dnd_edge_view_scroll.delay_ms = Some(integer()?);
        }
        "gestures.dnd-edge-view-scroll.max-speed" => {
            values.gestures.dnd_edge_view_scroll.max_speed = Some(number()?);
        }
        "gestures.dnd-edge-workspace-switch.trigger-width" => {
            values.gestures.dnd_edge_workspace_switch.trigger_width = Some(number()?);
        }
        "gestures.dnd-edge-workspace-switch.trigger-height" => {
            values.gestures.dnd_edge_workspace_switch.trigger_height = Some(number()?);
        }
        "gestures.dnd-edge-workspace-switch.delay-ms" => {
            values.gestures.dnd_edge_workspace_switch.delay_ms = Some(integer()?);
        }
        "gestures.dnd-edge-workspace-switch.max-speed" => {
            values.gestures.dnd_edge_workspace_switch.max_speed = Some(number()?);
        }
        _ => return Err(failure(format!("unsupported niri path: {path}"))),
    }
    Ok(())
}

fn niri_animation_mut<'a>(
    values: &'a mut NiriValues,
    group: &str,
) -> Option<&'a mut desktop_settings_model::niri::NiriAnimation> {
    match group {
        "workspace-switch" => Some(&mut values.animations_workspace_switch),
        "horizontal-view-movement" => Some(&mut values.animations_horizontal_view_movement),
        "window-movement" => Some(&mut values.animations_window_movement),
        "window-resize" => Some(&mut values.animations_window_resize),
        "config-notification-open-close" => {
            Some(&mut values.animations_config_notification_open_close)
        }
        "exit-confirmation-open-close" => Some(&mut values.animations_exit_confirmation_open_close),
        "screenshot-ui-open" => Some(&mut values.animations_screenshot_ui_open),
        "overview-open-close" => Some(&mut values.animations_overview_open_close),
        "recent-windows-close" => Some(&mut values.animations_recent_windows_close),
        _ => None,
    }
}

fn parse_calibration_matrix(value: &str) -> Result<Vec<f64>, CliError> {
    niri::parse_calibration_matrix(value).map_err(failure)
}

fn clear_spring_value(value: &str, path: &str) -> Result<(), CliError> {
    let text = value.trim().trim_matches('"');
    if !text.is_empty() && !text.eq_ignore_ascii_case("none") && !text.eq_ignore_ascii_case("null")
    {
        return Err(failure(format!(
            "{path} clears spring only with an empty value, none, or null"
        )));
    }
    Ok(())
}

fn set_path(
    table: &mut dyn TableLike,
    inline: bool,
    parts: &[&str],
    value: Value,
) -> Result<(), CliError> {
    if parts.len() == 1 {
        if let Some(item) = table.get_mut(parts[0]) {
            let mut new_value = value;
            if let Some(old_value) = item.as_value() {
                *new_value.decor_mut() = old_value.decor().clone();
            }
            *item = Item::Value(new_value);
        } else {
            table.insert(parts[0], Item::Value(value));
        }
        return Ok(());
    }
    if table.get(parts[0]).is_none() {
        let child = if inline {
            Item::Value(Value::InlineTable(InlineTable::new()))
        } else {
            Item::Table(Table::new())
        };
        table.insert(parts[0], child);
    }
    let item = table
        .get_mut(parts[0])
        .ok_or_else(|| failure("cannot create TOML path"))?;
    let child_inline = item.is_inline_table();
    let child = item
        .as_table_like_mut()
        .ok_or_else(|| failure(format!("{} is not a table", parts[0])))?;
    set_path(child, child_inline, &parts[1..], value)
}

fn merge_values<T>(
    current: &T,
    patch: &str,
    label: &str,
    component: ComponentArg,
) -> Result<T, CliError>
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    let patch: serde_json::Value = serde_json::from_str(patch)
        .map_err(|error| failure(format!("invalid {label} values: {error}")))?;
    if !patch.is_object() {
        return Err(failure(format!("{label} values must be a JSON object")));
    }
    let mut merged = serde_json::to_value(current)
        .map_err(|error| failure(format!("cannot serialize current {label} values: {error}")))?;
    merge_apply_json(component, &mut merged, &patch, &[]);
    let schema_label = format!("{label} values");
    validate_merged_keys(component, &merged, &schema_label)?;
    deserialize_strict(merged, &schema_label)
}

/// Merge `apply --data` JSON onto current values.
///
/// Objects merge recursively so partial documents keep untouched fields, but
/// an explicitly supplied empty object clears that map/object. Map-valued
/// component fields (`stasis` profiles, ReGreet env, Ashell keyboard-layout
/// labels) are replaced wholesale so entries can also be deleted.
fn merge_apply_json(
    component: ComponentArg,
    base: &mut serde_json::Value,
    patch: &serde_json::Value,
    path: &[&str],
) {
    if let (serde_json::Value::Object(base), serde_json::Value::Object(patch)) = (&mut *base, patch)
    {
        for (key, value) in patch {
            let mut child_path = path.to_vec();
            child_path.push(key);
            let replace = is_map_field(component, &child_path)
                || value.as_object().is_some_and(serde_json::Map::is_empty);
            if let Some(existing) = base.get_mut(key) {
                if replace {
                    *existing = value.clone();
                } else {
                    merge_apply_json(component, existing, value, &child_path);
                }
            } else {
                base.insert(key.clone(), value.clone());
            }
        }
        return;
    }
    *base = patch.clone();
}

fn is_map_field(component: ComponentArg, path: &[&str]) -> bool {
    matches!(
        (component, path),
        (ComponentArg::Stasis, ["profiles"])
            | (ComponentArg::Regreet, ["env"])
            | (ComponentArg::Ashell, ["keyboard_layout", "labels"])
    )
}

fn deserialize_strict<T>(value: serde_json::Value, label: &str) -> Result<T, CliError>
where
    T: serde::de::DeserializeOwned,
{
    let text = serde_json::to_string(&value)
        .map_err(|error| failure(format!("cannot serialize {label}: {error}")))?;
    let mut ignored = Vec::new();
    let parsed: Result<T, _> =
        serde_ignored::deserialize(&mut serde_json::Deserializer::from_str(&text), |path| {
            ignored.push(clean_ignored_path(&path.to_string()))
        });
    let parsed = parsed.map_err(|error| failure(format!("invalid {label}: {error}")))?;
    if !ignored.is_empty() {
        return Err(failure(format!(
            "unknown key in {label}: {}",
            ignored.join(", ")
        )));
    }
    Ok(parsed)
}

fn clean_ignored_path(path: &str) -> String {
    let mut cleaned = String::new();
    for segment in path.split('.') {
        let segment = segment.trim_end_matches('?');
        if segment.is_empty() {
            continue;
        }
        if !cleaned.is_empty() {
            cleaned.push('.');
        }
        cleaned.push_str(segment);
    }
    cleaned
}

fn joined_path(parent: &str, key: &str) -> String {
    if parent.is_empty() {
        key.to_owned()
    } else {
        format!("{parent}.{key}")
    }
}

fn validate_against_template(
    value: &serde_json::Value,
    template: &serde_json::Value,
    path: &str,
    label: &str,
) -> Result<(), CliError> {
    match (value, template) {
        (serde_json::Value::Object(object), serde_json::Value::Object(allowed)) => {
            for (key, child) in object {
                let Some(expected) = allowed.get(key) else {
                    return Err(failure(format!(
                        "unknown key in {label}: {}",
                        joined_path(path, key)
                    )));
                };
                validate_against_template(child, expected, &joined_path(path, key), label)?;
            }
        }
        (serde_json::Value::Array(items), serde_json::Value::Array(expected))
            if !expected.is_empty() =>
        {
            for (index, item) in items.iter().enumerate() {
                validate_against_template(item, &expected[0], &format!("{path}[{index}]"), label)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn validate_merged_keys(
    component: ComponentArg,
    value: &serde_json::Value,
    label: &str,
) -> Result<(), CliError> {
    match component {
        ComponentArg::Stasis => validate_stasis_keys(value, label),
        ComponentArg::Veila => validate_veila_keys(value, label),
        _ => Ok(()),
    }
}

fn validate_stasis_keys(value: &serde_json::Value, label: &str) -> Result<(), CliError> {
    let defaults = StasisDefaults {
        actions: vec![StasisAction::default()],
        ac: Some(vec![StasisAction::default()]),
        battery: Some(vec![StasisAction::default()]),
        ..StasisDefaults::default()
    };
    let profile = StasisProfile {
        mode: None,
        values: defaults.clone(),
    };
    let defaults_template = serde_json::to_value(&defaults)
        .map_err(|error| failure(format!("cannot serialize {label}: {error}")))?;
    let profile_template = serde_json::to_value(&profile)
        .map_err(|error| failure(format!("cannot serialize {label}: {error}")))?;
    if let Some(default) = value.get("default") {
        validate_against_template(default, &defaults_template, "default", label)?;
    }
    if let Some(serde_json::Value::Object(profiles)) = value.get("profiles") {
        for (name, profile) in profiles {
            validate_against_template(
                profile,
                &profile_template,
                &format!("profiles.{name}"),
                label,
            )?;
        }
    }
    Ok(())
}

fn validate_veila_keys(value: &serde_json::Value, label: &str) -> Result<(), CliError> {
    let power = PowerVisual {
        suspend: Some(PowerButtonVisual::default()),
        reboot: Some(PowerButtonVisual::default()),
        poweroff: Some(PowerButtonVisual::default()),
    };
    let weather = WeatherVisual {
        icon: Some(WeatherIconVisual::default()),
        temperature: Some(WeatherTemperatureVisual::default()),
        location: Some(WeatherLocationVisual::default()),
    };
    let now_playing = NowPlayingVisual {
        artwork: Some(NowPlayingArtworkVisual::default()),
        artist: Some(NowPlayingTextVisual::default()),
        title: Some(NowPlayingTextVisual::default()),
        ..NowPlayingVisual::default()
    };
    let visuals = Visuals {
        input: Some(InputVisual::default()),
        avatar: Some(AvatarVisual::default()),
        username: Some(UsernameVisual::default()),
        clock: Some(ClockVisual::default()),
        date: Some(DateVisual::default()),
        placeholder: Some(PlaceholderVisual::default()),
        reveal: Some(RevealVisual::default()),
        status: Some(StatusVisual::default()),
        eye: Some(EyeVisual::default()),
        caps_lock: Some(CapsLockVisual::default()),
        keyboard: Some(KeyboardVisual::default()),
        battery: Some(BatteryVisual::default()),
        power_status: Some(PowerStatusVisual::default()),
        power: Some(power),
        grid: Some(GridVisual::default()),
        weather: Some(weather),
        backdrop: vec![BackdropVisual::default()],
        layer: vec![LayerVisual::default()],
        now_playing: Some(now_playing),
        outputs: Some(OutputsVisual::default()),
        palette: Some(PaletteVisual::default()),
    };
    let template = VeilaValues {
        visuals: Some(visuals),
        ..VeilaValues::default()
    };
    let value_template = serde_json::to_value(&template)
        .map_err(|error| failure(format!("cannot serialize {label}: {error}")))?;
    validate_against_template(value, &value_template, "", label)
}

fn merge_json(base: &mut serde_json::Value, patch: &serde_json::Value) {
    if let (serde_json::Value::Object(base), serde_json::Value::Object(patch)) = (&mut *base, patch)
    {
        for (key, value) in patch {
            if let Some(existing) = base.get_mut(key) {
                merge_json(existing, value);
            } else {
                base.insert(key.clone(), value.clone());
            }
        }
        return;
    }
    *base = patch.clone();
}

fn merge_custom_module_json(base: &mut serde_json::Value, patch: &serde_json::Value) {
    if let (serde_json::Value::Object(base), serde_json::Value::Object(patch)) = (&mut *base, patch)
    {
        for (key, value) in patch {
            if key == "icons" {
                base.insert(key.clone(), value.clone());
            } else if let Some(existing) = base.get_mut(key) {
                merge_json(existing, value);
            } else {
                base.insert(key.clone(), value.clone());
            }
        }
        return;
    }
    *base = patch.clone();
}

#[allow(clippy::too_many_arguments)]
fn item_command(
    component: ComponentArg,
    kind: ItemKind,
    action: ItemAction,
    key: Option<&str>,
    index: Option<usize>,
    rule: Option<&str>,
    rule_index: Option<usize>,
    data: Option<&str>,
    clear: &[String],
    to: Option<usize>,
    profile: Option<&str>,
    config: Option<&Path>,
    overwrite: bool,
    settings_path: &Path,
) -> Result<ExitCode, CliError> {
    let detection = Detection::detect_with_settings(settings_path);
    require_component_available(component, &detection)?;
    print_app_theming_notice(component);
    if !clear.is_empty() && action != ItemAction::Update {
        return Err(failure("--clear is only available for item update"));
    }
    if profile.is_some()
        && !(component == ComponentArg::Stasis
            && (kind.is_stasis_action_blocks() || kind.is_stasis_list()))
    {
        return Err(failure(
            "--profile is only available for Stasis profile list and action operations",
        ));
    }
    if action == ItemAction::Rename && kind != ItemKind::Profiles {
        return Err(failure("rename is only available for Stasis profiles"));
    }
    let (config_path, original, source) = load_source(component, config)?;
    let mut root = match component {
        ComponentArg::Ashell => {
            let baseline = AshellConfig::parse(source.clone()).map_err(failure)?;
            serde_json::to_value(baseline.values())
                .map_err(|error| failure(format!("cannot serialize ashell values: {error}")))?
        }
        ComponentArg::Niri => {
            let baseline = NiriConfig::parse(source.clone()).map_err(failure)?;
            serde_json::to_value(baseline.values())
                .map_err(|error| failure(format!("cannot serialize niri values: {error}")))?
        }
        ComponentArg::Greetd => {
            let baseline = parse_greetd_baseline(source.clone())?;
            serde_json::to_value(baseline.values())
                .map_err(|error| failure(format!("cannot serialize greetd values: {error}")))?
        }
        ComponentArg::Regreet => {
            let baseline = parse_regreet_baseline(source.clone())?;
            serde_json::to_value(baseline.values())
                .map_err(|error| failure(format!("cannot serialize ReGreet values: {error}")))?
        }
        ComponentArg::Veila => {
            let baseline = VeilaConfig::parse(source.clone()).map_err(failure)?;
            serde_json::to_value(baseline.values())
                .map_err(|error| failure(format!("cannot serialize Veila values: {error}")))?
        }
        ComponentArg::Stasis => {
            let baseline = StasisConfig::parse(source.clone()).map_err(failure)?;
            serde_json::to_value(baseline.values())
                .map_err(|error| failure(format!("cannot serialize Stasis values: {error}")))?
        }
        ComponentArg::Raffi => {
            let baseline = parse_raffi_baseline(source.clone())?;
            serde_json::to_value(baseline.values())
                .map_err(|error| failure(format!("cannot serialize Raffi values: {error}")))?
        }
        ComponentArg::LogNotify => {
            let baseline = LogNotifyConfig::parse(source.clone()).map_err(failure)?;
            serde_json::to_value(baseline.values())
                .map_err(|error| failure(format!("cannot serialize log-notify values: {error}")))?
        }
    };
    if matches!(kind, ItemKind::WindowExcludes | ItemKind::LayerExcludes) {
        mutate_rule_excludes(
            &mut root, component, kind, rule, rule_index, action, index, data, clear, to,
        )?;
    } else {
        if rule_index.is_some() {
            return Err(failure(
                "--rule-index is only available for rule exclude operations",
            ));
        }
        mutate_item(
            &mut root, component, kind, action, key, index, data, clear, to, profile,
        )?;
    }
    validate_merged_keys(component, &root, &format!("{} item", component.label()))?;
    let proposed = match component {
        ComponentArg::Ashell => {
            let values: AshellValues = deserialize_strict(root, "ashell item")?;
            let baseline = AshellConfig::parse(source).map_err(failure)?;
            ashell::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Niri => {
            let values: NiriValues = deserialize_strict(root, "niri item")?;
            let baseline = NiriConfig::parse(source).map_err(failure)?;
            niri::apply::apply_full(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Greetd => {
            let values: GreetdValues = deserialize_strict(root, "greetd item")?;
            let baseline = parse_greetd_baseline(source)?;
            greetd::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Regreet => {
            let values: RegreetValues = deserialize_strict(root, "ReGreet item")?;
            let baseline = parse_regreet_baseline(source)?;
            regreet::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Veila => {
            let values: VeilaValues = deserialize_strict(root, "Veila item")?;
            let baseline = VeilaConfig::parse(source).map_err(failure)?;
            veila::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Stasis => {
            let values: StasisValues = deserialize_strict(root, "Stasis item")?;
            let baseline = StasisConfig::parse(source).map_err(failure)?;
            stasis::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Raffi => {
            let values: RaffiValues = deserialize_strict(root, "Raffi item")?;
            let baseline = parse_raffi_baseline(source)?;
            raffi::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::LogNotify => {
            let values: LogNotifyValues = deserialize_strict(root, "log-notify item")?;
            let baseline = LogNotifyConfig::parse(source).map_err(failure)?;
            log_notify::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
    };
    apply_proposed(
        component,
        &config_path,
        &original,
        &proposed,
        overwrite,
        &detection,
    )
}

#[allow(clippy::too_many_arguments)]
fn mutate_rule_excludes(
    root: &mut serde_json::Value,
    component: ComponentArg,
    kind: ItemKind,
    rule: Option<&str>,
    rule_index: Option<usize>,
    action: ItemAction,
    index: Option<usize>,
    data: Option<&str>,
    clear: &[String],
    to: Option<usize>,
) -> Result<(), CliError> {
    if component != ComponentArg::Niri {
        return Err(failure(format!(
            "{} is not available for {}",
            kind.label(),
            component.label()
        )));
    }
    let rules_key = if kind == ItemKind::WindowExcludes {
        "window_rules"
    } else {
        "layer_rules"
    };
    let rules = root
        .get_mut(rules_key)
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| failure(format!("no {rules_key} list")))?;
    let rule_index = if let Some(index) = rule_index {
        if index >= rules.len() {
            return Err(failure(format!("rule index {index} is out of range")));
        }
        index
    } else {
        let rule = rule.ok_or_else(|| failure("this operation needs --rule or --rule-index"))?;
        let primary = if kind == ItemKind::WindowExcludes {
            "app_id"
        } else {
            "namespace"
        };
        let matches: Vec<usize> = rules
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.get(primary).and_then(serde_json::Value::as_str) == Some(rule)
                    || (kind == ItemKind::WindowExcludes
                        && item.get("title").and_then(serde_json::Value::as_str) == Some(rule))
            })
            .map(|(index, _)| index)
            .collect();
        match matches.as_slice() {
            [] => return Err(failure(format!("rule {rule} not found"))),
            [index] => *index,
            _ => {
                return Err(failure(format!(
                    "rule {rule} is ambiguous; use --rule-index to select a rule"
                )));
            }
        }
    };
    let target = &mut rules[rule_index];
    let object = target
        .as_object_mut()
        .ok_or_else(|| failure("rule is not an object"))?;
    let excludes = object
        .entry("excludes")
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    if excludes.is_null() {
        *excludes = serde_json::Value::Array(Vec::new());
    }
    let excludes = excludes
        .as_array_mut()
        .ok_or_else(|| failure("rule excludes is not a list"))?;
    match action {
        ItemAction::Add => {
            let item = parse_item(data)?;
            let identity = match_identity_parts(&item);
            if excludes
                .iter()
                .any(|existing| match_identity_parts(existing) == identity)
            {
                return Err(failure(format!("{identity} already exists")));
            }
            excludes.push(item);
        }
        ItemAction::Update => {
            let position = index.ok_or_else(|| failure("this item needs --index"))?;
            let identity = {
                let slot = excludes
                    .get_mut(position)
                    .ok_or_else(|| failure(format!("index {position} is out of range")))?;
                if data.is_some() {
                    merge_json(slot, &parse_item(data)?);
                } else if clear.is_empty() {
                    return Err(failure("this operation needs --data"));
                }
                clear_json_keys(slot, clear)?;
                match_identity_parts(slot)
            };
            if excludes
                .iter()
                .enumerate()
                .any(|(other, item)| other != position && match_identity_parts(item) == identity)
            {
                return Err(failure(format!("{identity} already exists")));
            }
        }
        ItemAction::Delete => {
            let position = index.ok_or_else(|| failure("this item needs --index"))?;
            if position >= excludes.len() {
                return Err(failure(format!("index {position} is out of range")));
            }
            excludes.remove(position);
        }
        ItemAction::Move => {
            let position = index.ok_or_else(|| failure("this item needs --index"))?;
            let destination = to.ok_or_else(|| failure("move needs --to"))?;
            if position >= excludes.len() {
                return Err(failure(format!("index {position} is out of range")));
            }
            if destination >= excludes.len() {
                return Err(failure(format!(
                    "destination index {destination} is out of range"
                )));
            }
            let item = excludes.remove(position);
            excludes.insert(destination, item);
        }
        ItemAction::Rename => {
            return Err(failure("rename is only available for Stasis profiles"));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn mutate_item(
    root: &mut serde_json::Value,
    component: ComponentArg,
    kind: ItemKind,
    action: ItemAction,
    key: Option<&str>,
    index: Option<usize>,
    data: Option<&str>,
    clear: &[String],
    to: Option<usize>,
    profile: Option<&str>,
) -> Result<(), CliError> {
    if !kind.matches(component) {
        return Err(failure(format!(
            "{} is not available for {}",
            kind.label(),
            component.label()
        )));
    }
    if kind == ItemKind::Env {
        if !clear.is_empty() {
            return Err(failure("--clear is not available for environment items"));
        }
        return mutate_env(root, action, key, data);
    }
    if kind == ItemKind::Profiles {
        if !clear.is_empty() {
            return Err(failure("--clear is not available for profile items"));
        }
        return mutate_profiles(root, action, key, data);
    }
    if action == ItemAction::Rename {
        return Err(failure("rename is only available for Stasis profiles"));
    }
    if matches!(kind, ItemKind::OutputHotCorners | ItemKind::OutputModeline) {
        return mutate_output_array(root, kind, action, key, index, data, clear, to);
    }
    if kind.is_stasis_action_blocks() && action == ItemAction::Move {
        return Err(failure("move is not available for Stasis action blocks"));
    }
    if let Some(profile) = profile {
        let target = stasis_profile_mut(root, profile)?;
        return mutate_item_array(
            target,
            kind,
            &kind.path()[1..],
            action,
            key,
            index,
            data,
            clear,
            to,
        );
    }
    mutate_item_array(root, kind, kind.path(), action, key, index, data, clear, to)?;
    if kind.is_number_list() {
        let items = lookup_json_path(root, kind.path())
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| failure("calibration-matrix needs six numbers"))?;
        let matrix: Vec<f64> = items
            .iter()
            .map(|item| {
                item.as_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| failure("calibration-matrix needs finite numbers"))
            })
            .collect::<Result<_, _>>()?;
        desktop_settings_model::niri::validate_calibration_matrix(&matrix).map_err(failure)?;
    }
    Ok(())
}

fn stasis_profile_mut<'a>(
    root: &'a mut serde_json::Value,
    name: &str,
) -> Result<&'a mut serde_json::Value, CliError> {
    if !valid_profile_name(name) {
        return Err(failure(format!("invalid Stasis profile name: {name}")));
    }
    root.get_mut("profiles")
        .and_then(serde_json::Value::as_object_mut)
        .and_then(|profiles| profiles.get_mut(name))
        .ok_or_else(|| failure(format!("profile {name} not found")))
}

#[allow(clippy::too_many_arguments)]
fn mutate_item_array(
    root: &mut serde_json::Value,
    kind: ItemKind,
    path: &[&str],
    action: ItemAction,
    key: Option<&str>,
    index: Option<usize>,
    data: Option<&str>,
    clear: &[String],
    to: Option<usize>,
) -> Result<(), CliError> {
    match action {
        ItemAction::Add => {
            let mut item = if data.is_none()
                && key.is_some()
                && (kind.is_string_list() || kind.is_ashell_module_list())
            {
                serde_json::Value::String(key.unwrap_or_default().to_owned())
            } else if data.is_none() && key.is_some() && item_key_field(kind).is_some() {
                serde_json::json!({})
            } else {
                parse_item_for(kind, data)?
            };
            if kind.is_string_list()
                && let (Some(key), serde_json::Value::String(text)) = (key, &item)
                && text != key
            {
                return Err(failure(format!(
                    "{} item does not match --key",
                    kind.label()
                )));
            }
            if kind == ItemKind::WindowRules {
                if let Some(key) = key {
                    let (app_id, title) = match &item {
                        serde_json::Value::Object(object) => (
                            object
                                .get("app_id")
                                .and_then(serde_json::Value::as_str)
                                .map(str::to_owned),
                            object
                                .get("title")
                                .and_then(serde_json::Value::as_str)
                                .map(str::to_owned),
                        ),
                        _ => (None, None),
                    };
                    let has_identity = app_id
                        .as_deref()
                        .is_some_and(|value| !value.trim().is_empty())
                        || title
                            .as_deref()
                            .is_some_and(|value| !value.trim().is_empty());
                    if !has_identity {
                        if let Some(object) = item.as_object_mut() {
                            object.insert(
                                "app_id".to_owned(),
                                serde_json::Value::String(key.to_owned()),
                            );
                        }
                    } else if !item_matches_key(kind, &item, key) {
                        return Err(failure(format!(
                            "{} --key {key} does not match item app_id or title",
                            kind.label()
                        )));
                    }
                }
            } else if let (Some(key), Some(field)) = (key, item_key_field(kind))
                && let Some(object) = item.as_object_mut()
            {
                match object.get(field).and_then(serde_json::Value::as_str) {
                    Some(existing) if existing == key => {}
                    Some(existing) if existing.trim().is_empty() => {
                        object.insert(field.to_owned(), serde_json::Value::String(key.to_owned()));
                    }
                    Some(_) => {
                        return Err(failure(format!(
                            "{} --key {key} does not match item {field}",
                            kind.label()
                        )));
                    }
                    None => {
                        object.insert(field.to_owned(), serde_json::Value::String(key.to_owned()));
                    }
                }
            }
            if let Some(key) = key
                && item_identity(kind, &item).is_some()
                && !item_matches_key(kind, &item, key)
            {
                return Err(failure(format!(
                    "{} item does not match --key",
                    kind.label()
                )));
            }
            let items = item_array_at(root, path, kind)?;
            if kind.is_number_list() && item.is_array() {
                if let serde_json::Value::Array(values) = item {
                    items.extend(values);
                }
            } else {
                validate_list_item(kind, &item)?;
                if let Some(identity) = item_identity(kind, &item)
                    && items.iter().any(|existing| {
                        item_identity(kind, existing).as_deref() == Some(identity.as_str())
                    })
                {
                    return Err(failure(format!("{} already exists", identity)));
                }
                let unidentified_group = kind.is_ashell_module_list() && item.is_array();
                if (kind.requires_name()
                    || (!kind.is_new_veila()
                        && kind != ItemKind::Spawn
                        && !kind.is_niri_array()
                        && !unidentified_group))
                    && item_key(kind, &item).is_none_or(|name| name.trim().is_empty())
                {
                    return Err(failure(format!("{} needs a name/key", kind.label())));
                }
                items.push(item);
            }
        }
        ItemAction::Update => {
            let patch = if data.is_none() && !clear.is_empty() {
                serde_json::Value::Object(serde_json::Map::new())
            } else {
                parse_item_for(kind, data)?
            };
            let items = item_array_at(root, path, kind)?;
            let position = item_position(kind, items, key, index)?;
            if kind.is_string_list() || kind.is_number_list() || kind.is_ashell_module_list() {
                if !clear.is_empty() {
                    return Err(failure("--clear requires an object item"));
                }
                if kind.is_string_list() {
                    items[position] = patch;
                } else {
                    merge_json(&mut items[position], &patch);
                }
            } else if kind == ItemKind::SystemInfoIndicators || kind.is_ashell_color_list() {
                if !clear.is_empty() && !items[position].is_object() {
                    return Err(failure("--clear requires an object item"));
                }
                merge_json(&mut items[position], &patch);
                clear_json_keys(&mut items[position], clear)?;
            } else if kind == ItemKind::CustomModules {
                merge_custom_module_json(&mut items[position], &patch);
                clear_json_keys(&mut items[position], clear)?;
            } else {
                merge_json(&mut items[position], &patch);
                clear_json_keys(&mut items[position], clear)?;
            }
            validate_list_item(kind, &items[position])?;
            if kind.requires_name()
                && item_key(kind, &items[position]).is_none_or(|name| name.trim().is_empty())
            {
                return Err(failure(format!("{} needs a name", kind.label())));
            }
            if let Some(identity) = item_identity(kind, &items[position])
                && items.iter().enumerate().any(|(other, item)| {
                    other != position
                        && item_identity(kind, item).as_deref() == Some(identity.as_str())
                })
            {
                return Err(failure(format!("{identity} already exists")));
            }
        }
        ItemAction::Delete => {
            let empty = {
                let items = item_array_at(root, path, kind)?;
                let position = item_position(kind, items, key, index)?;
                items.remove(position);
                items.is_empty()
            };
            if empty && kind.is_niri_array() {
                set_json_path_null(root, kind.path());
            }
        }
        ItemAction::Move => {
            let destination = to.ok_or_else(|| failure("move needs --to"))?;
            let items = item_array_at(root, path, kind)?;
            let position = item_position(kind, items, key, index)?;
            if destination >= items.len() {
                return Err(failure(format!(
                    "destination index {destination} is out of range"
                )));
            }
            let item = items.remove(position);
            items.insert(destination, item);
        }
        ItemAction::Rename => {
            return Err(failure("rename is only available for Stasis profiles"));
        }
    }
    Ok(())
}

fn lookup_json_path<'a>(
    root: &'a serde_json::Value,
    path: &[&str],
) -> Option<&'a serde_json::Value> {
    let mut current = root;
    for segment in path {
        current = current.as_object()?.get(*segment)?;
    }
    Some(current)
}

fn mutate_env(
    root: &mut serde_json::Value,
    action: ItemAction,
    key: Option<&str>,
    data: Option<&str>,
) -> Result<(), CliError> {
    let key = key.ok_or_else(|| failure("this operation needs --key"))?;
    if action == ItemAction::Move {
        return Err(failure("move is not available for environment variables"));
    }
    let object = root
        .as_object_mut()
        .ok_or_else(|| failure("ReGreet values are not an object"))?;
    let entry = object
        .entry("env")
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    if entry.is_null() {
        *entry = serde_json::Value::Object(serde_json::Map::new());
    }
    let env = entry
        .as_object_mut()
        .ok_or_else(|| failure("env is not a table"))?;
    match action {
        ItemAction::Add | ItemAction::Update => {
            if action == ItemAction::Add && env.contains_key(key) {
                return Err(failure(format!("{key} already exists")));
            }
            if action == ItemAction::Update && !env.contains_key(key) {
                return Err(failure(format!("{key} not found")));
            }
            let item = parse_item(data)?;
            if let Some(extra) = item
                .as_object()
                .and_then(|object| object.keys().find(|field| field.as_str() != "value"))
            {
                return Err(failure(format!(
                    "environment item data only accepts \"value\" (unexpected {extra})"
                )));
            }
            let value = item
                .get("value")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| failure("item data needs a string \"value\""))?;
            env.insert(key.to_owned(), serde_json::Value::String(value.to_owned()));
        }
        ItemAction::Delete => {
            if env.remove(key).is_none() {
                return Err(failure(format!("{key} not found")));
            }
        }
        ItemAction::Move => unreachable!("move handled above"),
        ItemAction::Rename => {
            return Err(failure("rename is only available for Stasis profiles"));
        }
    }
    Ok(())
}

fn parse_profile_rename(data: Option<&str>) -> Result<String, CliError> {
    let value = parse_item_json(data)?;
    let name = match &value {
        serde_json::Value::String(name) => name.clone(),
        serde_json::Value::Object(map) => map
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| failure("rename data needs a string name"))?,
        _ => {
            return Err(failure(
                "rename data needs a JSON string or object with name",
            ));
        }
    };
    if !valid_profile_name(&name) {
        return Err(failure(format!("invalid Stasis profile name: {name}")));
    }
    Ok(name)
}

fn mutate_profiles(
    root: &mut serde_json::Value,
    action: ItemAction,
    key: Option<&str>,
    data: Option<&str>,
) -> Result<(), CliError> {
    let key = key.ok_or_else(|| failure("this operation needs --key"))?;
    if !valid_profile_name(key) {
        return Err(failure(format!("invalid Stasis profile name: {key}")));
    }
    let object = root
        .as_object_mut()
        .ok_or_else(|| failure("Stasis values are not an object"))?;
    let entry = object
        .entry("profiles")
        .or_insert_with(|| serde_json::json!({}));
    if entry.is_null() {
        *entry = serde_json::json!({});
    }
    let profiles = entry
        .as_object_mut()
        .ok_or_else(|| failure("profiles is not a table"))?;
    match action {
        ItemAction::Add => {
            if profiles.contains_key(key) {
                return Err(failure(format!("{key} already exists")));
            }
            let item = if data.is_some() {
                parse_item(data)?
            } else {
                serde_json::json!({"mode": "overlay"})
            };
            let item = if item.as_object().is_some_and(serde_json::Map::is_empty) {
                serde_json::json!({"mode": "overlay"})
            } else {
                item
            };
            profiles.insert(key.to_owned(), item);
        }
        ItemAction::Update => {
            let existing = profiles
                .get_mut(key)
                .ok_or_else(|| failure(format!("{key} not found")))?;
            merge_json(existing, &parse_item(data)?);
        }
        ItemAction::Delete => {
            if profiles.remove(key).is_none() {
                return Err(failure(format!("{key} not found")));
            }
        }
        ItemAction::Rename => {
            let new_name = parse_profile_rename(data)?;
            if !profiles.contains_key(key) {
                return Err(failure(format!("{key} not found")));
            }
            if new_name == key {
                return Ok(());
            }
            if profiles.contains_key(&new_name) {
                return Err(failure(format!("{new_name} already exists")));
            }
            let existing = profiles
                .remove(key)
                .ok_or_else(|| failure(format!("{key} not found")))?;
            profiles.insert(new_name, existing);
        }
        ItemAction::Move => {
            return Err(failure("move is not available for profiles"));
        }
    }
    Ok(())
}

fn item_array_at<'a>(
    root: &'a mut serde_json::Value,
    path: &[&str],
    kind: ItemKind,
) -> Result<&'a mut Vec<serde_json::Value>, CliError> {
    let mut current = root;
    for (position, segment) in path.iter().enumerate() {
        let is_leaf = position + 1 == path.len();
        if current.is_null() {
            *current = serde_json::json!({});
        }
        let object = current
            .as_object_mut()
            .ok_or_else(|| failure(format!("{} is not an object", kind.label())))?;
        let entry = object.entry((*segment).to_owned()).or_insert_with(|| {
            if is_leaf {
                serde_json::Value::Array(Vec::new())
            } else {
                serde_json::json!({})
            }
        });
        if entry.is_null() {
            *entry = if is_leaf {
                serde_json::Value::Array(Vec::new())
            } else {
                serde_json::json!({})
            };
        }
        current = entry;
    }
    current
        .as_array_mut()
        .ok_or_else(|| failure(format!("{} is not a list", kind.label())))
}

fn item_position(
    kind: ItemKind,
    items: &[serde_json::Value],
    key: Option<&str>,
    index: Option<usize>,
) -> Result<usize, CliError> {
    if kind.requires_index() || index.is_some() {
        let index = index.ok_or_else(|| failure("this item needs --index"))?;
        if index >= items.len() {
            return Err(failure(format!("index {index} is out of range")));
        }
        return Ok(index);
    }
    let key = key.ok_or_else(|| failure("this item needs --key"))?;
    let matches: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item_matches_key(kind, item, key))
        .map(|(index, _)| index)
        .collect();
    match matches.as_slice() {
        [] => Err(failure(format!("{key} not found"))),
        [index] => Ok(*index),
        _ => Err(failure(format!(
            "{key} is ambiguous; use --index to select a rule"
        ))),
    }
}

fn item_matches_key(kind: ItemKind, item: &serde_json::Value, key: &str) -> bool {
    if kind == ItemKind::WindowRules {
        return item.get("app_id").and_then(serde_json::Value::as_str) == Some(key)
            || item.get("title").and_then(serde_json::Value::as_str) == Some(key);
    }
    item_key(kind, item).as_deref() == Some(key)
        || (kind == ItemKind::SystemInfoIndicators
            && item.get("Name").and_then(serde_json::Value::as_str) == Some(key))
}

fn item_key(kind: ItemKind, item: &serde_json::Value) -> Option<String> {
    if kind == ItemKind::WindowRules {
        return item
            .get("app_id")
            .and_then(serde_json::Value::as_str)
            .or_else(|| item.get("title").and_then(serde_json::Value::as_str))
            .map(str::to_owned);
    }
    if kind.is_string_list() {
        return item.as_str().map(str::to_owned);
    }
    if kind.is_ashell_module_list() {
        return item.as_str().map(str::to_owned);
    }
    if kind == ItemKind::SystemInfoIndicators {
        return match item {
            serde_json::Value::String(text) => Some(text.clone()),
            serde_json::Value::Object(map) => map
                .get("Disk")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            _ => None,
        };
    }
    if kind.is_ashell_color_list() {
        return match item {
            serde_json::Value::String(text) => Some(text.clone()),
            serde_json::Value::Object(map) => map
                .get("base")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            _ => None,
        };
    }
    let field = match kind {
        ItemKind::Binds | ItemKind::RecentWindowsBinds => "key",
        ItemKind::Workspaces => "name",
        ItemKind::LayerRules => "namespace",
        ItemKind::Spawn
        | ItemKind::Env
        | ItemKind::WindowExcludes
        | ItemKind::LayerExcludes
        | ItemKind::LayeredBlobs
        | ItemKind::TabletCalibrationMatrix
        | ItemKind::TouchCalibrationMatrix
        | ItemKind::OutputHotCorners
        | ItemKind::OutputModeline => {
            return None;
        }
        ItemKind::SlideshowFiles
        | ItemKind::NowPlayingInclude
        | ItemKind::NowPlayingExclude
        | ItemKind::LayoutPresetColumnWidths
        | ItemKind::LayoutPresetWindowHeights
        | ItemKind::SwitchLidOpen
        | ItemKind::SwitchLidClose
        | ItemKind::SwitchTabletModeOn
        | ItemKind::SwitchTabletModeOff
        | ItemKind::GameBlacklist
        | ItemKind::ExtraGames
        | ItemKind::MediaBlacklist
        | ItemKind::InhibitApps
        | ItemKind::SuspendInhibitApps
        | ItemKind::SuspendInhibitMedia
        | ItemKind::NotificationsBlocklist
        | ItemKind::TrayBlocklist
        | ItemKind::SystemInfoDiskMounts
        | ItemKind::SettingsIndicators
        | ItemKind::WorkspacesNames
        | ItemKind::TempoFormats
        | ItemKind::TempoTimezones
        | ItemKind::MediaPlayerIndicatorFields => {
            unreachable!("handled by is_string_list")
        }
        ItemKind::ModulesLeft
        | ItemKind::ModulesCenter
        | ItemKind::ModulesRight
        | ItemKind::SystemInfoIndicators
        | ItemKind::AppearanceWorkspaceColors
        | ItemKind::AppearanceSpecialWorkspaceColors => unreachable!("handled above"),
        ItemKind::WebSearch
        | ItemKind::Outputs
        | ItemKind::Environment
        | ItemKind::CustomModules
        | ItemKind::CustomButtons
        | ItemKind::BackgroundOutputs
        | ItemKind::VisualsBackdrop
        | ItemKind::VisualsLayer
        | ItemKind::ActionBlocks
        | ItemKind::AcActionBlocks
        | ItemKind::BatteryActionBlocks => "name",
        ItemKind::Profiles => return None,
        ItemKind::Sources => "path",
        ItemKind::WindowRules => unreachable!("handled above"),
    };
    item.get(field)?.as_str().map(str::to_owned)
}

fn match_identity_parts(item: &serde_json::Value) -> String {
    fn part(out: &mut String, name: &str, value: Option<String>) {
        out.push_str(name);
        out.push('=');
        match value {
            Some(value) => {
                out.push_str(&value.len().to_string());
                out.push(':');
                out.push_str(&value);
            }
            None => out.push('-'),
        }
        out.push(';');
    }
    let text = |field: &str| {
        item.get(field)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let flag = |field: &str| {
        item.get(field)
            .and_then(serde_json::Value::as_bool)
            .map(|value| value.to_string())
    };
    let mut key = String::new();
    for field in ["app_id", "title", "namespace"] {
        part(&mut key, field, text(field));
    }
    for field in [
        "is_active",
        "is_focused",
        "is_active_in_column",
        "is_window_cast_target",
        "is_floating",
        "is_urgent",
        "at_startup",
    ] {
        part(&mut key, field, flag(field));
    }
    key
}

fn rule_excludes_identity(item: &serde_json::Value) -> String {
    let mut keys: Vec<String> = item
        .get("excludes")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .map(match_identity_parts)
        .collect();
    keys.sort();
    let mut out = format!("excludes={}:", keys.len());
    for key in keys {
        out.push_str(&key.len().to_string());
        out.push(':');
        out.push_str(&key);
    }
    out
}

fn item_identity(kind: ItemKind, item: &serde_json::Value) -> Option<String> {
    fn part(out: &mut String, name: &str, value: Option<String>) {
        out.push_str(name);
        out.push('=');
        match value {
            Some(value) => {
                out.push_str(&value.len().to_string());
                out.push(':');
                out.push_str(&value);
            }
            None => out.push('-'),
        }
        out.push(';');
    }
    let field_text = |field: &str| {
        item.get(field)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let field_bool = |field: &str| {
        item.get(field)
            .and_then(serde_json::Value::as_bool)
            .map(|value| value.to_string())
    };
    if kind == ItemKind::WindowRules {
        let app_id = field_text("app_id");
        let title = field_text("title");
        if app_id.is_none() && title.is_none() {
            return None;
        }
        let mut key = match_identity_parts(item);
        key.push('|');
        key.push_str(&rule_excludes_identity(item));
        return Some(key);
    }
    if kind == ItemKind::LayerRules {
        field_text("namespace")?;
        let mut key = String::new();
        part(&mut key, "namespace", field_text("namespace"));
        part(&mut key, "at-startup", field_bool("at_startup"));
        key.push('|');
        key.push_str(&rule_excludes_identity(item));
        return Some(key);
    }
    if kind.is_ashell_module_list() && item.is_array() {
        return serde_json::to_string(item)
            .ok()
            .map(|json| format!("group:{json}"));
    }
    item_key(kind, item)
}

fn clear_json_keys(value: &mut serde_json::Value, keys: &[String]) -> Result<(), CliError> {
    if keys.is_empty() {
        return Ok(());
    }
    let object = value
        .as_object_mut()
        .ok_or_else(|| failure("--clear requires an object item"))?;
    for key in keys {
        if object.remove(key).is_none() {
            return Err(failure(format!("--clear key {key} not found")));
        }
    }
    Ok(())
}

fn set_json_path_null(root: &mut serde_json::Value, path: &[&str]) -> bool {
    let Some((last, parents)) = path.split_last() else {
        return false;
    };
    let mut current = root;
    for segment in parents {
        let Some(next) = current.get_mut(*segment) else {
            return false;
        };
        current = next;
    }
    let Some(slot) = current.get_mut(*last) else {
        return false;
    };
    *slot = serde_json::Value::Null;
    true
}

fn parse_item_json(data: Option<&str>) -> Result<serde_json::Value, CliError> {
    let data = data.ok_or_else(|| failure("this operation needs --data"))?;
    serde_json::from_str(data).map_err(|error| failure(format!("invalid item JSON: {error}")))
}

fn parse_item(data: Option<&str>) -> Result<serde_json::Value, CliError> {
    let value = parse_item_json(data)?;
    if !value.is_object() {
        return Err(failure("item data must be a JSON object"));
    }
    Ok(value)
}

fn parse_item_for(kind: ItemKind, data: Option<&str>) -> Result<serde_json::Value, CliError> {
    if kind.is_number_list() {
        let value = parse_item_json(data)?;
        fn valid_number(value: &serde_json::Value) -> bool {
            value.as_f64().is_some_and(f64::is_finite)
        }
        fn valid_numbers(value: &serde_json::Value) -> bool {
            value
                .as_array()
                .is_some_and(|items| !items.is_empty() && items.iter().all(valid_number))
        }
        return match &value {
            serde_json::Value::Number(number) if number.as_f64().is_some_and(f64::is_finite) => {
                Ok(value)
            }
            serde_json::Value::Array(_) if valid_numbers(&value) => Ok(value),
            serde_json::Value::Object(map) => match map.get("value") {
                Some(inner @ serde_json::Value::Number(_)) if valid_number(inner) => {
                    Ok(inner.clone())
                }
                Some(inner @ serde_json::Value::Array(_)) if valid_numbers(inner) => {
                    Ok(inner.clone())
                }
                _ => Err(failure("number item data needs finite numbers")),
            },
            _ => Err(failure(
                "number item data must be a finite JSON number or list",
            )),
        };
    }
    if kind.is_ashell_module_list() {
        return parse_module_item(data);
    }
    if kind == ItemKind::SystemInfoIndicators {
        return parse_system_indicator_item(data);
    }
    if kind.is_ashell_color_list() {
        return parse_appearance_color_item(data);
    }
    if !kind.is_string_list() {
        return parse_item(data);
    }
    let value = parse_item_json(data)?;
    match &value {
        serde_json::Value::String(_) => Ok(value),
        serde_json::Value::Object(map) => {
            for field in ["value", "path", "name"] {
                if let Some(serde_json::Value::String(text)) = map.get(field) {
                    return Ok(serde_json::Value::String(text.clone()));
                }
            }
            Err(failure("string list item data needs a string"))
        }
        _ => Err(failure("string list item data must be a JSON string")),
    }
}

fn parse_module_item(data: Option<&str>) -> Result<serde_json::Value, CliError> {
    let value = parse_item_json(data)?;
    if let serde_json::Value::Object(map) = &value {
        if let Some(inner) = map.get("value").or_else(|| map.get("name")) {
            return Ok(inner.clone());
        }
        if let Some(inner) = map.get("group").or_else(|| map.get("modules")) {
            return Ok(inner.clone());
        }
    }
    Ok(value)
}

fn parse_system_indicator_item(data: Option<&str>) -> Result<serde_json::Value, CliError> {
    let value = parse_item_json(data)?;
    if let serde_json::Value::Object(map) = &value
        && !map.contains_key("Disk")
        && let Some(inner) = map.get("value")
    {
        return Ok(inner.clone());
    }
    Ok(value)
}

fn parse_appearance_color_item(data: Option<&str>) -> Result<serde_json::Value, CliError> {
    let value = parse_item_json(data)?;
    if let serde_json::Value::Object(map) = &value
        && !map.contains_key("base")
        && let Some(inner) = map.get("value")
    {
        return Ok(inner.clone());
    }
    Ok(value)
}

fn validate_list_item(kind: ItemKind, item: &serde_json::Value) -> Result<(), CliError> {
    if kind == ItemKind::Sources {
        let path = item
            .get("path")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| failure("source item needs a string path"))?;
        if path.trim().is_empty() {
            return Err(failure("source item path must not be empty"));
        }
        return Ok(());
    }
    if kind.is_string_list() {
        let text = item
            .as_str()
            .ok_or_else(|| failure(format!("{} needs a string item", kind.label())))?;
        if text.trim().is_empty() {
            return Err(failure(format!("{} needs a non-empty value", kind.label())));
        }
        return Ok(());
    }
    if kind.is_ashell_module_list() {
        return match item {
            serde_json::Value::String(text) if !text.trim().is_empty() => Ok(()),
            serde_json::Value::Array(names)
                if !names.is_empty()
                    && names
                        .iter()
                        .all(|name| name.as_str().is_some_and(|text| !text.trim().is_empty())) =>
            {
                Ok(())
            }
            _ => Err(failure("module item needs a non-empty name or group")),
        };
    }
    if kind == ItemKind::RecentWindowsBinds {
        let bind: desktop_settings_model::niri::NiriRecentWindowBind =
            serde_json::from_value(item.clone())
                .map_err(|error| failure(format!("invalid recent-windows bind: {error}")))?;
        bind.validate().map_err(failure)?;
        return Ok(());
    }
    if kind == ItemKind::SystemInfoIndicators {
        return match item {
            serde_json::Value::String(text) if !text.trim().is_empty() => Ok(()),
            serde_json::Value::Object(map) if map.contains_key("Disk") => {
                let valid_disk = map
                    .get("Disk")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|disk| !disk.trim().is_empty());
                let valid_name = map.get("Name").is_none_or(serde_json::Value::is_string);
                if valid_disk && valid_name {
                    Ok(())
                } else {
                    Err(failure(
                        "system-info Disk indicator needs a non-empty Disk path and string Name",
                    ))
                }
            }
            _ => Err(failure(
                "system-info indicator needs a string or a Disk object",
            )),
        };
    }
    if kind.is_ashell_color_list() {
        return match item {
            serde_json::Value::String(text) if !text.trim().is_empty() => Ok(()),
            serde_json::Value::Object(map) => {
                let valid_base = map
                    .get("base")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|base| !base.trim().is_empty());
                if valid_base {
                    Ok(())
                } else {
                    Err(failure(
                        "appearance color needs a non-empty base or color string",
                    ))
                }
            }
            _ => Err(failure(
                "appearance color needs a color string or an object with base",
            )),
        };
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn mutate_output_array(
    root: &mut serde_json::Value,
    kind: ItemKind,
    action: ItemAction,
    key: Option<&str>,
    index: Option<usize>,
    data: Option<&str>,
    clear: &[String],
    to: Option<usize>,
) -> Result<(), CliError> {
    let output_name = key.ok_or_else(|| failure("this operation needs --key OUTPUT"))?;
    let outputs = root
        .get_mut("outputs")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| failure("no outputs list"))?;
    let output = outputs
        .iter_mut()
        .find(|output| output.get("name").and_then(serde_json::Value::as_str) == Some(output_name))
        .ok_or_else(|| failure(format!("output {output_name} not found")))?;
    let object = output
        .as_object_mut()
        .ok_or_else(|| failure("output is not an object"))?;
    let items = if kind == ItemKind::OutputHotCorners {
        let hot = object
            .entry("hot_corners")
            .or_insert_with(|| serde_json::json!({"off": false, "corners": []}));
        if hot.is_null() {
            *hot = serde_json::json!({"off": false, "corners": []});
        }
        let hot_object = hot
            .as_object_mut()
            .ok_or_else(|| failure("output hot_corners is not an object"))?;
        if action == ItemAction::Add {
            hot_object.insert("off".to_owned(), serde_json::Value::Bool(false));
        }
        hot_object
            .entry("corners")
            .or_insert_with(|| serde_json::Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| failure("output hot corners is not a list"))?
    } else {
        let modeline = object
            .entry("modeline")
            .or_insert_with(|| serde_json::Value::Array(Vec::new()));
        if modeline.is_null() {
            *modeline = serde_json::Value::Array(Vec::new());
        }
        modeline
            .as_array_mut()
            .ok_or_else(|| failure("output modeline is not a list"))?
    };
    if kind == ItemKind::OutputModeline {
        match action {
            ItemAction::Add => {
                if !items.is_empty() {
                    return Err(failure(
                        "output already has a modeline; use update to change a token",
                    ));
                }
                let tokens = parse_modeline_add(data)?;
                items.extend(tokens.into_iter().map(serde_json::Value::String));
                return Ok(());
            }
            ItemAction::Delete => {
                return Err(failure(
                    "output modeline has a fixed 11-argument shape; deleting a token is not allowed",
                ));
            }
            ItemAction::Update | ItemAction::Move | ItemAction::Rename => {}
        }
    }
    match action {
        ItemAction::Add => {
            let item = parse_item_for(kind, data)?;
            if kind == ItemKind::OutputHotCorners && items.iter().any(|existing| existing == &item)
            {
                return Err(failure("hot corner already exists"));
            }
            items.push(item);
        }
        ItemAction::Update => {
            let position = index.ok_or_else(|| failure("this item needs --index"))?;
            let slot = items
                .get_mut(position)
                .ok_or_else(|| failure(format!("index {position} is out of range")))?;
            if kind == ItemKind::OutputHotCorners {
                if data.is_some() {
                    merge_json(slot, &parse_item_for(kind, data)?);
                } else if clear.is_empty() {
                    return Err(failure("this operation needs --data"));
                }
                clear_json_keys(slot, clear)?;
            } else {
                if !clear.is_empty() {
                    return Err(failure("--clear is not available for modeline tokens"));
                }
                *slot = parse_item_for(kind, data)?;
            }
        }
        ItemAction::Delete => {
            let position = index.ok_or_else(|| failure("this item needs --index"))?;
            if position >= items.len() {
                return Err(failure(format!("index {position} is out of range")));
            }
            items.remove(position);
        }
        ItemAction::Move => {
            let position = index.ok_or_else(|| failure("this item needs --index"))?;
            let destination = to.ok_or_else(|| failure("move needs --to"))?;
            if position >= items.len() {
                return Err(failure(format!("index {position} is out of range")));
            }
            if destination >= items.len() {
                return Err(failure(format!(
                    "destination index {destination} is out of range"
                )));
            }
            let item = items.remove(position);
            items.insert(destination, item);
        }
        ItemAction::Rename => {
            return Err(failure("rename is only available for Stasis profiles"));
        }
    }
    Ok(())
}

fn item_key_field(kind: ItemKind) -> Option<&'static str> {
    match kind {
        ItemKind::Binds | ItemKind::RecentWindowsBinds => Some("key"),
        ItemKind::LayerRules => Some("namespace"),
        ItemKind::WindowRules => Some("app_id"),
        ItemKind::Workspaces
        | ItemKind::Environment
        | ItemKind::Outputs
        | ItemKind::CustomModules
        | ItemKind::CustomButtons
        | ItemKind::WebSearch
        | ItemKind::BackgroundOutputs
        | ItemKind::VisualsBackdrop
        | ItemKind::VisualsLayer
        | ItemKind::ActionBlocks
        | ItemKind::AcActionBlocks
        | ItemKind::BatteryActionBlocks => Some("name"),
        ItemKind::Sources => Some("path"),
        _ => None,
    }
}

fn parse_modeline_add(data: Option<&str>) -> Result<Vec<String>, CliError> {
    let value = parse_item_json(data)?;
    let tokens: Vec<String> = match value {
        serde_json::Value::Array(items) => items
            .into_iter()
            .map(|item| match item {
                serde_json::Value::String(text) => Ok(text),
                _ => Err(failure("output modeline tokens must be strings")),
            })
            .collect::<Result<_, _>>()?,
        serde_json::Value::String(text) => niri::split_argv(&text),
        _ => {
            return Err(failure("output modeline needs 11 string arguments"));
        }
    };
    if tokens.len() != 11 {
        return Err(failure("output modeline needs exactly 11 arguments"));
    }
    Ok(tokens)
}

impl ItemKind {
    fn label(self) -> &'static str {
        match self {
            Self::Outputs => "outputs",
            Self::Environment => "environment",
            Self::Spawn => "spawn-at-startup",
            Self::Binds => "binds",
            Self::RecentWindowsBinds => "recent-windows binds",
            Self::Workspaces => "workspaces",
            Self::WindowRules => "window rules",
            Self::LayerRules => "layer rules",
            Self::WindowExcludes => "window rule excludes",
            Self::LayerExcludes => "layer rule excludes",
            Self::LayoutPresetColumnWidths => "preset column widths",
            Self::LayoutPresetWindowHeights => "preset window heights",
            Self::SwitchLidOpen => "lid-open command",
            Self::SwitchLidClose => "lid-close command",
            Self::SwitchTabletModeOn => "tablet-mode-on command",
            Self::SwitchTabletModeOff => "tablet-mode-off command",
            Self::OutputHotCorners => "output hot corners",
            Self::OutputModeline => "output modeline",
            Self::TabletCalibrationMatrix => "tablet calibration matrix",
            Self::TouchCalibrationMatrix => "touch calibration matrix",
            Self::CustomModules => "custom modules",
            Self::CustomButtons => "custom buttons",
            Self::ModulesLeft => "left modules",
            Self::ModulesCenter => "center modules",
            Self::ModulesRight => "right modules",
            Self::NotificationsBlocklist => "notifications blocklist",
            Self::TrayBlocklist => "tray blocklist",
            Self::SystemInfoDiskMounts => "disk mounts",
            Self::SettingsIndicators => "settings indicators",
            Self::WorkspacesNames => "workspace names",
            Self::SystemInfoIndicators => "system info indicators",
            Self::TempoFormats => "tempo formats",
            Self::TempoTimezones => "tempo timezones",
            Self::MediaPlayerIndicatorFields => "media player indicator fields",
            Self::AppearanceWorkspaceColors => "workspace colors",
            Self::AppearanceSpecialWorkspaceColors => "special workspace colors",
            Self::Env => "environment variables",
            Self::WebSearch => "web searches",
            Self::BackgroundOutputs => "background outputs",
            Self::SlideshowFiles => "slideshow files",
            Self::LayeredBlobs => "layered blobs",
            Self::NowPlayingInclude => "now playing include players",
            Self::NowPlayingExclude => "now playing exclude players",
            Self::VisualsBackdrop => "visuals backdrop",
            Self::VisualsLayer => "visuals layer",
            Self::GameBlacklist => "game blacklist",
            Self::ExtraGames => "extra games",
            Self::MediaBlacklist => "media blacklist",
            Self::InhibitApps => "inhibit applications",
            Self::SuspendInhibitApps => "suspend inhibit applications",
            Self::SuspendInhibitMedia => "suspend inhibit media",
            Self::ActionBlocks => "action blocks",
            Self::AcActionBlocks => "AC action blocks",
            Self::BatteryActionBlocks => "battery action blocks",
            Self::Profiles => "profiles",
            Self::Sources => "sources",
        }
    }

    fn matches(self, component: ComponentArg) -> bool {
        match self {
            Self::Outputs
            | Self::Environment
            | Self::Spawn
            | Self::Binds
            | Self::RecentWindowsBinds
            | Self::Workspaces
            | Self::WindowRules
            | Self::LayerRules
            | Self::WindowExcludes
            | Self::LayerExcludes
            | Self::LayoutPresetColumnWidths
            | Self::LayoutPresetWindowHeights
            | Self::SwitchLidOpen
            | Self::SwitchLidClose
            | Self::SwitchTabletModeOn
            | Self::SwitchTabletModeOff
            | Self::OutputHotCorners
            | Self::OutputModeline
            | Self::TabletCalibrationMatrix
            | Self::TouchCalibrationMatrix => {
                matches!(component, ComponentArg::Niri)
            }
            Self::CustomModules
            | Self::CustomButtons
            | Self::ModulesLeft
            | Self::ModulesCenter
            | Self::ModulesRight
            | Self::NotificationsBlocklist
            | Self::TrayBlocklist
            | Self::SystemInfoDiskMounts
            | Self::SettingsIndicators
            | Self::WorkspacesNames
            | Self::SystemInfoIndicators
            | Self::TempoFormats
            | Self::TempoTimezones
            | Self::MediaPlayerIndicatorFields
            | Self::AppearanceWorkspaceColors
            | Self::AppearanceSpecialWorkspaceColors => {
                matches!(component, ComponentArg::Ashell)
            }
            Self::Env => matches!(component, ComponentArg::Regreet),
            Self::WebSearch => matches!(component, ComponentArg::Raffi),
            Self::BackgroundOutputs
            | Self::SlideshowFiles
            | Self::LayeredBlobs
            | Self::NowPlayingInclude
            | Self::NowPlayingExclude
            | Self::VisualsBackdrop
            | Self::VisualsLayer => matches!(component, ComponentArg::Veila),
            Self::GameBlacklist
            | Self::ExtraGames
            | Self::MediaBlacklist
            | Self::InhibitApps
            | Self::SuspendInhibitApps
            | Self::SuspendInhibitMedia
            | Self::ActionBlocks
            | Self::AcActionBlocks
            | Self::BatteryActionBlocks
            | Self::Profiles => matches!(component, ComponentArg::Stasis),
            Self::Sources => matches!(component, ComponentArg::LogNotify),
        }
    }

    fn path(self) -> &'static [&'static str] {
        match self {
            Self::Outputs => &["outputs"],
            Self::Environment => &["environment"],
            Self::Spawn => &["spawn_at_startup"],
            Self::Binds => &["keybinds"],
            Self::RecentWindowsBinds => &["recent_windows_binds"],
            Self::Workspaces => &["workspaces"],
            Self::WindowRules => &["window_rules"],
            Self::LayerRules => &["layer_rules"],
            Self::WindowExcludes => &["window_rules"],
            Self::LayerExcludes => &["layer_rules"],
            Self::LayoutPresetColumnWidths => &["layout_preset_column_widths"],
            Self::LayoutPresetWindowHeights => &["layout_preset_window_heights"],
            Self::SwitchLidOpen => &["switch_events", "lid_open"],
            Self::SwitchLidClose => &["switch_events", "lid_close"],
            Self::SwitchTabletModeOn => &["switch_events", "tablet_mode_on"],
            Self::SwitchTabletModeOff => &["switch_events", "tablet_mode_off"],
            Self::OutputHotCorners => &["outputs"],
            Self::OutputModeline => &["outputs"],
            Self::TabletCalibrationMatrix => &["input_tablet", "calibration_matrix"],
            Self::TouchCalibrationMatrix => &["input_touch", "calibration_matrix"],
            Self::CustomModules => &["CustomModule"],
            Self::CustomButtons => &["settings", "CustomButton"],
            Self::ModulesLeft => &["modules", "left"],
            Self::ModulesCenter => &["modules", "center"],
            Self::ModulesRight => &["modules", "right"],
            Self::NotificationsBlocklist => &["notifications", "blocklist"],
            Self::TrayBlocklist => &["tray", "blocklist"],
            Self::SystemInfoDiskMounts => &["system_info", "disk", "mounts"],
            Self::SettingsIndicators => &["settings", "indicators"],
            Self::WorkspacesNames => &["workspaces", "workspace_names"],
            Self::SystemInfoIndicators => &["system_info", "indicators"],
            Self::TempoFormats => &["tempo", "formats"],
            Self::TempoTimezones => &["tempo", "timezones"],
            Self::MediaPlayerIndicatorFields => &["media_player", "indicator_fields"],
            Self::AppearanceWorkspaceColors => &["appearance", "workspace_colors"],
            Self::AppearanceSpecialWorkspaceColors => &["appearance", "special_workspace_colors"],
            Self::Env => &["env"],
            Self::WebSearch => &["web_searches"],
            Self::BackgroundOutputs => &["background", "outputs"],
            Self::SlideshowFiles => &["background", "slideshow", "files"],
            Self::LayeredBlobs => &["background", "layered", "blobs"],
            Self::NowPlayingInclude => &["now_playing", "include_players"],
            Self::NowPlayingExclude => &["now_playing", "exclude_players"],
            Self::VisualsBackdrop => &["visuals", "backdrop"],
            Self::VisualsLayer => &["visuals", "layer"],
            Self::GameBlacklist => &["default", "game_blacklist"],
            Self::ExtraGames => &["default", "extra_games"],
            Self::MediaBlacklist => &["default", "media_blacklist"],
            Self::InhibitApps => &["default", "inhibit_apps"],
            Self::SuspendInhibitApps => &["default", "suspend_inhibit_apps"],
            Self::SuspendInhibitMedia => &["default", "suspend_inhibit_media"],
            Self::ActionBlocks => &["default", "actions"],
            Self::AcActionBlocks => &["default", "ac"],
            Self::BatteryActionBlocks => &["default", "battery"],
            Self::Profiles => &["profiles"],
            Self::Sources => &["source"],
        }
    }

    fn is_string_list(self) -> bool {
        matches!(
            self,
            Self::SlideshowFiles
                | Self::NowPlayingInclude
                | Self::NowPlayingExclude
                | Self::LayoutPresetColumnWidths
                | Self::LayoutPresetWindowHeights
                | Self::SwitchLidOpen
                | Self::SwitchLidClose
                | Self::SwitchTabletModeOn
                | Self::SwitchTabletModeOff
                | Self::OutputHotCorners
                | Self::OutputModeline
                | Self::GameBlacklist
                | Self::ExtraGames
                | Self::MediaBlacklist
                | Self::InhibitApps
                | Self::SuspendInhibitApps
                | Self::SuspendInhibitMedia
                | Self::NotificationsBlocklist
                | Self::TrayBlocklist
                | Self::SystemInfoDiskMounts
                | Self::SettingsIndicators
                | Self::WorkspacesNames
                | Self::TempoFormats
                | Self::TempoTimezones
                | Self::MediaPlayerIndicatorFields
        )
    }

    fn is_ashell_module_list(self) -> bool {
        matches!(
            self,
            Self::ModulesLeft | Self::ModulesCenter | Self::ModulesRight
        )
    }

    fn is_ashell_color_list(self) -> bool {
        matches!(
            self,
            Self::AppearanceWorkspaceColors | Self::AppearanceSpecialWorkspaceColors
        )
    }

    fn is_number_list(self) -> bool {
        matches!(
            self,
            Self::TabletCalibrationMatrix | Self::TouchCalibrationMatrix
        )
    }

    fn is_niri_array(self) -> bool {
        matches!(
            self,
            Self::LayoutPresetColumnWidths
                | Self::LayoutPresetWindowHeights
                | Self::SwitchLidOpen
                | Self::SwitchLidClose
                | Self::SwitchTabletModeOn
                | Self::SwitchTabletModeOff
                | Self::OutputHotCorners
                | Self::OutputModeline
                | Self::TabletCalibrationMatrix
                | Self::TouchCalibrationMatrix
        )
    }

    fn requires_index(self) -> bool {
        matches!(
            self,
            Self::Spawn
                | Self::LayeredBlobs
                | Self::TabletCalibrationMatrix
                | Self::TouchCalibrationMatrix
        )
    }

    fn is_new_veila(self) -> bool {
        matches!(
            self,
            Self::BackgroundOutputs
                | Self::SlideshowFiles
                | Self::LayeredBlobs
                | Self::NowPlayingInclude
                | Self::NowPlayingExclude
                | Self::VisualsBackdrop
                | Self::VisualsLayer
        )
    }

    fn requires_name(self) -> bool {
        matches!(self, Self::BackgroundOutputs)
    }

    fn is_stasis_action_blocks(self) -> bool {
        matches!(
            self,
            Self::ActionBlocks | Self::AcActionBlocks | Self::BatteryActionBlocks
        )
    }

    fn is_stasis_list(self) -> bool {
        matches!(
            self,
            Self::GameBlacklist
                | Self::ExtraGames
                | Self::MediaBlacklist
                | Self::InhibitApps
                | Self::SuspendInhibitApps
                | Self::SuspendInhibitMedia
        )
    }
}

fn load_preferences() -> Result<(ConfigPaths, Preferences), CliError> {
    let paths = ConfigPaths::resolve(&PathOverrides::default()).map_err(failure)?;
    let preferences = Preferences::load(&paths.preferences).map_err(failure)?;
    Ok((paths, preferences))
}

fn resolve_resize(
    explicit: Option<ResizeMode>,
    paths: &ConfigPaths,
    preferences: &mut Preferences,
) -> Result<ResizeMode, CliError> {
    let Some(mode) = explicit else {
        return Ok(preferences.resize());
    };
    preferences.awww_resize = Some(mode);
    preferences.save(&paths.preferences).map_err(failure)?;
    Ok(mode)
}

fn awww_session(
    image: &Path,
    resize: Option<ResizeMode>,
    json: bool,
    settings_path: &Path,
) -> Result<ExitCode, CliError> {
    let detection = Detection::detect_with_settings(settings_path);
    require_system_config(&detection)?;
    if !detection.feature_enabled(Feature::AwwwSession) {
        return Err(failure(format!(
            "awww-session is disabled in {} (features.awww_session is false)",
            detection.system_config_path().display()
        )));
    }
    let home = env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| failure("HOME is not set"))?;
    validate_home_path(&home).map_err(failure)?;
    let image = wallpaper::resolve_image(image).map_err(failure)?;
    let awww = detection
        .awww_session
        .clone()
        .ok_or_else(|| failure("awww not found on PATH"))?;
    let (paths, mut preferences) = load_preferences()?;
    let resize = resolve_resize(resize, &paths, &mut preferences)?;
    wallpaper::set(&awww, &image, resize).map_err(failure)?;
    let marker = wallpaper::ensure_seed_marker(&home).map_err(|error| {
        failure(format!(
            "wallpaper changed, but the awww-session marker could not be created: {error}"
        ))
    })?;
    if json {
        let value = serde_json::json!({
            "image": image.display().to_string(),
            "marker": marker.display().to_string(),
            "resize": resize.as_str(),
        });
        let rendered = serde_json::to_string_pretty(&value).map_err(invalid)?;
        println!("{rendered}");
    } else {
        println!("wallpaper set: {}", image.display());
    }
    Ok(ExitCode::SUCCESS)
}

fn awww_set(
    image: &Path,
    resize: Option<ResizeMode>,
    config: Option<&Path>,
    overwrite: bool,
    detection: &Detection,
) -> Result<ExitCode, CliError> {
    require_awww_with_niri(detection)?;
    let image = wallpaper::resolve_image(image).map_err(failure)?;
    let awww = detection
        .awww
        .clone()
        .ok_or_else(|| failure("awww not found on PATH"))?;
    let (paths, mut preferences) = load_preferences()?;
    let explicit_resize = resize;
    let resize = explicit_resize.unwrap_or_else(|| preferences.resize());
    let (config_path, original, source) = load_source(ComponentArg::Niri, config)?;
    let baseline = NiriConfig::parse(source).map_err(failure)?;
    let mut values = baseline.values().clone();
    let image_text = image.to_string_lossy().into_owned();
    let changed = niri::wallpaper::set_image(&mut values, &image_text, resize.as_str());
    let proposed = if changed {
        niri::apply::apply_full(&baseline, &values)
            .map_err(failure)?
            .into_bytes()
    } else {
        original.clone()
    };
    match apply_proposed_checked(
        ComponentArg::Niri,
        &config_path,
        &original,
        &proposed,
        overwrite,
        detection,
    )? {
        ApplyProposed::ValidationRejected => return Ok(ExitCode::from(1)),
        ApplyProposed::Applied => {}
    }
    if let Some(mode) = explicit_resize
        && preferences.awww_resize != Some(mode)
    {
        preferences.awww_resize = Some(mode);
        preferences.save(&paths.preferences).map_err(|error| {
            failure(format!(
                "wallpaper config saved, but preferences could not be saved: {error}"
            ))
        })?;
    }
    wallpaper::set(&awww, &image, resize).map_err(|error| {
        failure(format!(
            "wallpaper config saved, but the running wallpaper could not be updated: {error}"
        ))
    })?;
    Ok(ExitCode::SUCCESS)
}

fn require_awww_with_niri(detection: &Detection) -> Result<(), CliError> {
    require_system_config(detection)?;
    if detection.awww.is_none() {
        return Err(failure("awww not found on PATH"));
    }
    if !detection.is_available(Component::Niri) {
        if !detection.feature_enabled(Feature::Niri) {
            return Err(failure(format!(
                "niri is disabled in {} (features.niri is false)",
                detection.system_config_path().display()
            )));
        }
        return Err(failure("niri not found on PATH"));
    }
    Ok(())
}

fn awww_remove(
    config: Option<&Path>,
    overwrite: bool,
    detection: &Detection,
) -> Result<ExitCode, CliError> {
    require_awww_with_niri(detection)?;
    let (config_path, original, source) = load_source(ComponentArg::Niri, config)?;
    let baseline = NiriConfig::parse(source).map_err(failure)?;
    let mut values = baseline.values().clone();
    if !niri::wallpaper::remove_entries(&mut values) {
        return Ok(ExitCode::SUCCESS);
    }
    let proposed = niri::apply::apply_full(&baseline, &values)
        .map_err(failure)?
        .into_bytes();
    apply_proposed(
        ComponentArg::Niri,
        &config_path,
        &original,
        &proposed,
        overwrite,
        detection,
    )
}

fn apply_values(
    component: ComponentArg,
    data: &str,
    config: Option<&Path>,
    overwrite: bool,
    settings_path: &Path,
) -> Result<ExitCode, CliError> {
    let detection = Detection::detect_with_settings(settings_path);
    require_component_available(component, &detection)?;
    print_app_theming_notice(component);
    let (target_path, before, text) = load_source(component, config)?;
    let next = match component {
        ComponentArg::Ashell => {
            let baseline = AshellConfig::parse(text).map_err(failure)?;
            let values = merge_values(baseline.values(), data, "ashell", component)?;
            ashell::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Niri => {
            let baseline = NiriConfig::parse(text).map_err(failure)?;
            let values = merge_values(baseline.values(), data, "niri", component)?;
            niri::apply::apply_full(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Greetd => {
            let baseline = parse_greetd_baseline(text)?;
            let values: GreetdValues = merge_values(baseline.values(), data, "greetd", component)?;
            greetd::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Regreet => {
            let baseline = parse_regreet_baseline(text)?;
            let values: RegreetValues =
                merge_values(baseline.values(), data, "ReGreet", component)?;
            regreet::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Veila => {
            let baseline = VeilaConfig::parse(text).map_err(failure)?;
            let values: VeilaValues = merge_values(baseline.values(), data, "Veila", component)?;
            veila::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Stasis => {
            let baseline = StasisConfig::parse(text).map_err(failure)?;
            let values: StasisValues = merge_values(baseline.values(), data, "Stasis", component)?;
            stasis::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::Raffi => {
            let baseline = parse_raffi_baseline(text)?;
            let values: RaffiValues = merge_values(baseline.values(), data, "Raffi", component)?;
            raffi::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
        ComponentArg::LogNotify => {
            let baseline = LogNotifyConfig::parse(text).map_err(failure)?;
            let values: LogNotifyValues =
                merge_values(baseline.values(), data, "log-notify", component)?;
            log_notify::apply::apply(&baseline, &values)
                .map_err(failure)?
                .into_bytes()
        }
    };
    apply_proposed(
        component,
        &target_path,
        &before,
        &next,
        overwrite,
        &detection,
    )
}

fn reset_component(
    component: ComponentArg,
    config: Option<&Path>,
    overwrite: bool,
    settings_path: &Path,
) -> Result<ExitCode, CliError> {
    let detection = Detection::detect_with_settings(settings_path);
    require_component_available(component, &detection)?;
    if component != ComponentArg::Ashell {
        return Err(failure(
            "reset is only available for ashell; other configs are never emptied",
        ));
    }
    let (config_path, original) = load_current(component, config)?;
    apply_proposed(
        component,
        &config_path,
        &original,
        b"",
        overwrite,
        &detection,
    )
}

fn copy_system_config(
    component: ComponentArg,
    system_config: Option<&Path>,
    overwrite: bool,
    settings_path: &Path,
) -> Result<ExitCode, CliError> {
    if component != ComponentArg::LogNotify {
        return Err(failure(
            "copy-system-config is only available for log-notify",
        ));
    }
    let detection = Detection::detect_with_settings(settings_path);
    require_component_available(component, &detection)?;
    let system_path = system_config
        .unwrap_or_else(|| Path::new(desktop_settings_core::paths::LOG_NOTIFY_SYSTEM_CONFIG));
    let Some(bytes) = guard::read_optional(system_path).map_err(failure)? else {
        return Err(failure(format!(
            "system log-notify config not found: {}",
            system_path.display()
        )));
    };
    let report =
        validate_bytes(component, &bytes, Some(system_path), &detection).map_err(failure)?;
    match validation_outcome(&report) {
        ValidationOutcome::Valid => {}
        ValidationOutcome::Rejected => {
            print_report(&report);
            return Ok(ExitCode::from(1));
        }
        ValidationOutcome::Runtime => return Err(validator_runtime_error(&report)),
    }
    let path = config_path(component, None)?;
    let existing = guard::read_optional(&path).map_err(failure)?;
    if existing.is_some() && !overwrite {
        return Err(failure(format!(
            "user log-notify config already exists: {}; use --overwrite",
            path.display()
        )));
    }
    let original = existing.unwrap_or_default();
    apply_proposed(component, &path, &original, &bytes, overwrite, &detection)
}

fn load_source(
    component: ComponentArg,
    config: Option<&Path>,
) -> Result<(PathBuf, Vec<u8>, String), CliError> {
    let (path, original) = load_current(component, config)?;
    let source = String::from_utf8(original.clone())
        .map_err(|error| failure(format!("{path:?} is not UTF-8: {error}")))?;
    Ok((path, original, source))
}

fn load_current(
    component: ComponentArg,
    config: Option<&Path>,
) -> Result<(PathBuf, Vec<u8>), CliError> {
    let path = config_path(component, config)?;
    let original = guard::read(&path).map_err(failure)?;
    Ok((path, original))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ApplyProposed {
    Applied,
    ValidationRejected,
}

fn apply_proposed(
    component: ComponentArg,
    path: &Path,
    original: &[u8],
    proposed: &[u8],
    overwrite: bool,
    detection: &Detection,
) -> Result<ExitCode, CliError> {
    Ok(
        match apply_proposed_checked(component, path, original, proposed, overwrite, detection)? {
            ApplyProposed::Applied => ExitCode::SUCCESS,
            ApplyProposed::ValidationRejected => ExitCode::from(1),
        },
    )
}

fn apply_proposed_checked(
    component: ComponentArg,
    path: &Path,
    original: &[u8],
    proposed: &[u8],
    overwrite: bool,
    detection: &Detection,
) -> Result<ApplyProposed, CliError> {
    let report = validate_bytes(component, proposed, Some(path), detection).map_err(failure)?;
    match validation_outcome(&report) {
        ValidationOutcome::Valid => {}
        ValidationOutcome::Rejected => {
            print_report(&report);
            return Ok(ApplyProposed::ValidationRejected);
        }
        ValidationOutcome::Runtime => {
            print_report(&report);
            return Err(validator_runtime_error(&report));
        }
    }
    if let Some(privileged) = privileged_component(component)
        && !target_can_be_written_directly(component, path)
    {
        let outcome = privilege::apply_with_pkexec(privileged, path, original, proposed, overwrite)
            .map_err(failure)?;
        if let Some(backup) = outcome.backup {
            println!("applied {} (backup: {})", path.display(), backup.display());
        } else {
            println!("applied {}", path.display());
        }
        return Ok(ApplyProposed::Applied);
    }
    let report_for_apply = report.clone();
    match apply::apply(path, original, proposed, overwrite, move |_| {
        Ok(report_for_apply)
    }) {
        Ok(outcome) => {
            if let Some(backup) = outcome.backup {
                println!("applied {} (backup: {})", path.display(), backup.display());
            } else {
                println!("applied {}", path.display());
            }
            Ok(ApplyProposed::Applied)
        }
        Err(ApplyError::ValidationRejected(report)) => {
            print_report(&report);
            Ok(ApplyProposed::ValidationRejected)
        }
        Err(ApplyError::ExternalChange) => Err(failure(
            "configuration changed on disk; rerun with --overwrite to replace it",
        )),
        Err(error) => Err(failure(error)),
    }
}

fn validate_bytes(
    component: ComponentArg,
    content: &[u8],
    config: Option<&Path>,
    detection: &Detection,
) -> Result<ValidationReport, String> {
    match component {
        ComponentArg::Ashell => {
            let validator = detection
                .ashell_validate
                .as_deref()
                .ok_or_else(|| "ashell-validate not found on PATH".to_owned())?;
            validate::validate_ashell(validator, content).map_err(|error| error.to_string())
        }
        ComponentArg::Niri => {
            let niri = detection
                .niri
                .as_deref()
                .ok_or_else(|| "niri not found on PATH".to_owned())?;
            match config {
                Some(config) => validate::validate_niri_draft(niri, config, content),
                None => validate::validate_niri(niri, content),
            }
            .map_err(|error| error.to_string())
        }
        ComponentArg::Raffi => {
            let validator = detection
                .raffi_validate
                .as_deref()
                .ok_or_else(|| "raffi-validate not found on PATH".to_owned())?;
            let report =
                validate::validate_raffi(validator, content).map_err(|error| error.to_string())?;
            if validation_outcome(&report) == ValidationOutcome::Valid
                && let Ok(text) = std::str::from_utf8(content)
                && let Err(error) = RaffiConfig::parse(text)
            {
                return Ok(ValidationReport {
                    exit_code: Some(1),
                    stdout: String::new(),
                    stderr: error.to_string(),
                    truncated: false,
                });
            }
            Ok(report)
        }
        ComponentArg::Stasis => {
            let validator = detection
                .stasis_validate
                .as_deref()
                .ok_or_else(|| "stasis-validate not found on PATH".to_owned())?;
            validate::validate_stasis(validator, content).map_err(|error| error.to_string())
        }
        ComponentArg::Veila => {
            let validator = detection
                .veila_validate
                .as_deref()
                .ok_or_else(|| "veila-validate not found on PATH".to_owned())?;
            match config {
                Some(config) => validate::validate_veila_draft(validator, config, content),
                None => validate::validate_veila(validator, content),
            }
            .map_err(|error| error.to_string())
        }
        ComponentArg::Regreet => {
            let text = std::str::from_utf8(content)
                .map_err(|error| format!("ReGreet config is not UTF-8: {error}"))?;
            match RegreetConfig::parse(text) {
                Ok(_) => Ok(ValidationReport {
                    exit_code: Some(0),
                    stdout: String::new(),
                    stderr: String::new(),
                    truncated: false,
                }),
                Err(error) => Ok(ValidationReport {
                    exit_code: Some(1),
                    stdout: String::new(),
                    stderr: error.to_string(),
                    truncated: false,
                }),
            }
        }
        ComponentArg::Greetd => {
            let validator = detection
                .greetd_validate
                .as_deref()
                .ok_or_else(|| "greetd-validate not found on PATH".to_owned())?;
            let report =
                validate::validate_greetd(validator, content).map_err(|error| error.to_string())?;
            if validation_outcome(&report) == ValidationOutcome::Valid
                && let Ok(text) = std::str::from_utf8(content)
                && let Err(error) = GreetdConfig::parse(text)
            {
                return Ok(ValidationReport {
                    exit_code: Some(1),
                    stdout: String::new(),
                    stderr: error.to_string(),
                    truncated: false,
                });
            }
            Ok(report)
        }
        ComponentArg::LogNotify => {
            let validator = detection
                .log_notify
                .as_deref()
                .ok_or_else(|| "log-notify not found on PATH".to_owned())?;
            let report = validate::validate_log_notify(validator, content)
                .map_err(|error| error.to_string())?;
            if validation_outcome(&report) == ValidationOutcome::Valid
                && let Ok(text) = std::str::from_utf8(content)
                && let Err(error) = LogNotifyConfig::parse(text)
            {
                return Ok(ValidationReport {
                    exit_code: Some(1),
                    stdout: String::new(),
                    stderr: error.to_string(),
                    truncated: false,
                });
            }
            Ok(report)
        }
    }
}

fn privileged_component(component: ComponentArg) -> Option<PrivilegedComponent> {
    match component {
        ComponentArg::Greetd => Some(PrivilegedComponent::Greetd),
        ComponentArg::Regreet => Some(PrivilegedComponent::Regreet),
        _ => None,
    }
}

fn target_can_be_written_directly(component: ComponentArg, path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if is_fixed_privileged_target(component, path) || parent.exists() {
        return privilege::directory_writable(parent);
    }
    let mut ancestor = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    loop {
        if ancestor.exists() {
            return ancestor.is_dir() && privilege::directory_writable(ancestor);
        }
        match ancestor.parent() {
            Some(next) if !next.as_os_str().is_empty() => ancestor = next,
            Some(_) => return privilege::directory_writable(Path::new(".")),
            None => return false,
        }
    }
}

fn is_fixed_privileged_target(component: ComponentArg, path: &Path) -> bool {
    let fixed = match component {
        ComponentArg::Greetd => Path::new("/etc/greetd/config.toml"),
        ComponentArg::Regreet => Path::new("/etc/greetd/regreet.toml"),
        _ => return false,
    };
    path == fixed
}

fn privileged_apply(
    component: &str,
    target: &Path,
    original: &Path,
    proposed: &Path,
    overwrite: bool,
) -> Result<ExitCode, CliError> {
    let component = PrivilegedComponent::parse(component)
        .ok_or_else(|| failure("unknown privileged component"))?;
    privilege::privileged_apply(component, target, original, proposed, overwrite)
        .map_err(failure)?;
    Ok(ExitCode::SUCCESS)
}

fn apps_command(
    command: AppsCommand,
    settings_path: &Path,
    mimeapps_config: Option<&Path>,
) -> Result<ExitCode, CliError> {
    let detection = Detection::detect_with_settings(settings_path);
    require_system_config(&detection)?;
    if !detection.feature_enabled(Feature::Applications) {
        return Err(failure(format!(
            "applications is disabled in {} (features.applications is false)",
            detection.system_config_path().display()
        )));
    }
    if !detection.feature_enabled(Feature::Niri) {
        return Err(failure(format!(
            "niri is disabled in {} (features.niri is false)",
            detection.system_config_path().display()
        )));
    }
    if !detection.is_available(Component::Niri) {
        return Err(failure("niri not found on PATH"));
    }
    match command {
        AppsCommand::List { search } => apps_list(&search),
        AppsCommand::Show { role, mime_type } => {
            apps_show(role, mime_type.as_deref(), mimeapps_config)
        }
        AppsCommand::Set {
            role,
            mime_type,
            desktop,
        } => apps_set(role, mime_type.as_deref(), &desktop, mimeapps_config),
        AppsCommand::Reset { role, mime_type } => {
            apps_reset(role, mime_type.as_deref(), mimeapps_config)
        }
    }
}

fn settings_command(command: SettingsCommand, settings_path: &Path) -> Result<ExitCode, CliError> {
    match command {
        SettingsCommand::Show { json } => {
            let loaded = system_config::load_file(settings_path).map_err(failure)?;
            if json {
                let mut features = serde_json::Map::new();
                for feature in Feature::ALL {
                    features.insert(
                        feature.key().to_owned(),
                        serde_json::Value::Bool(loaded.config.enabled(feature)),
                    );
                }
                let value = serde_json::json!({
                    "path": loaded.path.display().to_string(),
                    "features": features,
                });
                let rendered = serde_json::to_string_pretty(&value).map_err(invalid)?;
                println!("{rendered}");
            } else {
                println!("path: {}", loaded.path.display());
                for feature in Feature::ALL {
                    println!(
                        "{}: {}",
                        feature.key(),
                        if loaded.config.enabled(feature) {
                            "true"
                        } else {
                            "false"
                        }
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        SettingsCommand::Set { feature, value } => {
            let Some(parsed_feature) = Feature::parse(&feature) else {
                let known = Feature::ALL
                    .iter()
                    .map(|feature| feature.key())
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(failure(format!(
                    "unknown feature `{feature}` (known: {known})"
                )));
            };
            let enabled = match value.as_str() {
                "true" => true,
                "false" => false,
                _ => return Err(failure("feature value must be true or false")),
            };
            let loaded = system_config::load_file(settings_path).map_err(failure)?;
            let original = loaded.source.clone().into_bytes();
            let proposed = system_config::update_feature(&loaded.source, parsed_feature, enabled)
                .map_err(failure)?;
            let outcome = system_config::apply_system_config(
                settings_path,
                &original,
                proposed.as_bytes(),
                false,
            )
            .map_err(failure)?;
            if let Some(backup) = outcome.backup {
                println!(
                    "applied {} (backup: {})",
                    settings_path.display(),
                    backup.display()
                );
            } else {
                println!("applied {}", settings_path.display());
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn apps_path(mimeapps_config: Option<&Path>) -> Result<PathBuf, CliError> {
    if let Some(path) = mimeapps_config {
        return Ok(path.to_path_buf());
    }
    let paths = ConfigPaths::resolve(&PathOverrides::default()).map_err(failure)?;
    Ok(paths.mimeapps)
}

fn load_mimeapps(
    mimeapps_config: Option<&Path>,
) -> Result<(PathBuf, Vec<u8>, MimeappsConfig), CliError> {
    let path = apps_path(mimeapps_config)?;
    let original = guard::read(&path).map_err(|error| failure(error.to_string()))?;
    let source = String::from_utf8(original.clone())
        .map_err(|error| failure(format!("{path:?} is not UTF-8: {error}")))?;
    let config = MimeappsConfig::parse(source).map_err(failure)?;
    Ok((path, original, config))
}

fn write_mimeapps(
    path: &Path,
    original: &[u8],
    values: &MimeappsValues,
    config: &MimeappsConfig,
) -> Result<ExitCode, CliError> {
    let proposed = mimeapps::apply(config, values)
        .map_err(failure)?
        .into_bytes();
    let report = ValidationReport {
        exit_code: Some(0),
        stdout: String::new(),
        stderr: String::new(),
        truncated: false,
    };
    let apply_report = report.clone();
    match apply::apply(path, original, &proposed, false, move |_| Ok(apply_report)) {
        Ok(outcome) => {
            if let Some(backup) = outcome.backup {
                println!("applied {} (backup: {})", path.display(), backup.display());
            } else {
                println!("applied {}", path.display());
            }
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => Err(failure(error)),
    }
}

fn apps_list(search: &str) -> Result<ExitCode, CliError> {
    let search = search.to_lowercase();
    for app in applications::discover() {
        if search.is_empty()
            || app.name.to_lowercase().contains(&search)
            || app.id.to_lowercase().contains(&search)
        {
            println!("{}\t{}", app.id, app.name);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn apps_show(
    role: Option<RoleArg>,
    mime_type: Option<&str>,
    mimeapps_config: Option<&Path>,
) -> Result<ExitCode, CliError> {
    if let Some(mime_type) = mime_type {
        mimeapps::validate_mime_type(mime_type).map_err(failure)?;
    }
    let path = apps_path(mimeapps_config)?;
    let values = applications::effective_defaults(&path);
    let defaults = &values.defaults;
    match (role, mime_type) {
        (Some(role), None) => {
            let Some((_, keys)) = ROLES.iter().find(|(name, _)| *name == role.name()) else {
                return Err(failure("unknown role"));
            };
            for key in *keys {
                let value = defaults
                    .get(*key)
                    .map(|value| value.join(";"))
                    .unwrap_or_default();
                println!("{key}={value}");
            }
        }
        (None, Some(mime_type)) => {
            println!(
                "{}",
                defaults
                    .get(mime_type)
                    .map(|value| value.join(";"))
                    .unwrap_or_default()
            );
        }
        _ => return Err(failure("apps show needs --role or --type")),
    }
    Ok(ExitCode::SUCCESS)
}

fn apps_set(
    role: Option<RoleArg>,
    mime_type: Option<&str>,
    desktop: &str,
    mimeapps_config: Option<&Path>,
) -> Result<ExitCode, CliError> {
    mimeapps::validate_desktop_id(desktop).map_err(failure)?;
    let apps: Vec<DesktopApp> = applications::discover();
    let Some(app) = apps.iter().find(|app| app.id == desktop) else {
        return Err(failure(format!("{desktop} is not installed")));
    };
    if let Some(mime_type) = mime_type {
        mimeapps::validate_mime_type(mime_type).map_err(failure)?;
    }
    if let Some(mime_type) = mime_type
        && !app.mime_types.iter().any(|declared| declared == mime_type)
    {
        eprintln!("notice: {desktop} does not declare {mime_type}");
    }
    let (path, original, config) = load_mimeapps(mimeapps_config)?;
    let mut values = config.values().clone();
    match (role, mime_type) {
        (Some(role), None) => {
            let (_, keys) = ROLES
                .iter()
                .find(|(name, _)| *name == role.name())
                .ok_or_else(|| failure("unknown role"))?;
            for key in *keys {
                values
                    .defaults
                    .insert((*key).to_owned(), vec![desktop.to_owned()]);
            }
        }
        (None, Some(mime_type)) => {
            values
                .defaults
                .insert(mime_type.to_owned(), vec![desktop.to_owned()]);
        }
        _ => return Err(failure("apps set needs --role or --type")),
    }
    write_mimeapps(&path, &original, &values, &config)
}

fn apps_reset(
    role: Option<RoleArg>,
    mime_type: Option<&str>,
    mimeapps_config: Option<&Path>,
) -> Result<ExitCode, CliError> {
    if let Some(mime_type) = mime_type {
        mimeapps::validate_mime_type(mime_type).map_err(failure)?;
    }
    let (path, original, config) = load_mimeapps(mimeapps_config)?;
    let mut values = config.values().clone();
    match (role, mime_type) {
        (Some(role), None) => {
            let (_, keys) = ROLES
                .iter()
                .find(|(name, _)| *name == role.name())
                .ok_or_else(|| failure("unknown role"))?;
            for key in *keys {
                values.defaults.remove(*key);
            }
        }
        (None, Some(mime_type)) => {
            values.defaults.remove(mime_type);
        }
        _ => return Err(failure("apps reset needs --role or --type")),
    }
    write_mimeapps(&path, &original, &values, &config)
}

fn preferences(lang: Option<&str>, awww_resize: Option<ResizeMode>) -> Result<ExitCode, CliError> {
    let paths = ConfigPaths::resolve(&PathOverrides::default()).map_err(failure)?;
    let mut preferences = Preferences::load(&paths.preferences).map_err(failure)?;
    let mut changed = false;
    if let Some(lang) = lang {
        let locale = Locale::from_tag(lang)
            .ok_or_else(|| failure(format!("unsupported language: {lang}")))?;
        preferences.language = Some(locale.tag().to_owned());
        changed = true;
    }
    if let Some(resize) = awww_resize {
        preferences.awww_resize = Some(resize);
        changed = true;
    }
    if changed {
        preferences.save(&paths.preferences).map_err(failure)?;
    }
    println!(
        "{}",
        preferences
            .language
            .as_deref()
            .unwrap_or(Locale::EnUs.tag())
    );
    Ok(ExitCode::SUCCESS)
}

fn print_about(settings_path: &Path) {
    println!("dsctl {}", env!("CARGO_PKG_VERSION"));
    println!("ashell schema: {ASHELL_SCHEMA_VERSION}");
    println!("greetd schema: {GREETD_SCHEMA_VERSION}");
    println!("veila schema: {VEILA_SCHEMA_VERSION}");
    println!("stasis schema: {STASIS_SCHEMA_VERSION}");
    println!("raffi schema: {RAFFI_SCHEMA_VERSION}");
    println!("niri target: {NIRI_TARGET_VERSION}");
    let detection = Detection::detect_with_settings(settings_path);
    if detection.is_available(Component::Niri)
        && let Some(version) = niri_version(&detection)
    {
        println!("niri version: {version}");
        if !version.starts_with("25.11") {
            eprintln!("dsctl: warning: niri {version} is outside the supported 25.11.x range");
        }
    }
    for (label, path) in [
        ("ashell-validate", detection.ashell_validate.as_deref()),
        ("greetd-validate", detection.greetd_validate.as_deref()),
        ("veila-validate", detection.veila_validate.as_deref()),
        ("stasis-validate", detection.stasis_validate.as_deref()),
        ("raffi-validate", detection.raffi_validate.as_deref()),
    ] {
        if let Some(path) = path {
            println!("{label}: {}", path.display());
        }
    }
    for component in Component::ALL {
        println!(
            "{}: {}",
            component.label(),
            detection
                .binary(component)
                .map_or_else(|| "not found".to_owned(), |path| path.display().to_string())
        );
    }
}

fn niri_version(detection: &Detection) -> Option<String> {
    let niri = detection.niri.as_deref()?;
    let mut command = std::process::Command::new(niri);
    command.arg("--version");
    let captured = subprocess::run(
        &mut command,
        Limits {
            timeout: NIRI_VERSION_TIMEOUT,
            output_limit: NIRI_VERSION_OUTPUT_LIMIT,
        },
    )
    .ok()?;
    if !captured.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&captured.stdout);
    text.split_whitespace().nth(1).map(str::to_owned)
}

fn config_path(component: ComponentArg, config: Option<&Path>) -> Result<PathBuf, CliError> {
    if let Some(path) = config {
        return Ok(path.to_path_buf());
    }
    let paths = ConfigPaths::resolve(&PathOverrides::default()).map_err(failure)?;
    Ok(match component {
        ComponentArg::Ashell => paths.ashell,
        ComponentArg::Niri => paths.niri,
        ComponentArg::Greetd => paths.greetd,
        ComponentArg::Regreet => paths.regreet,
        ComponentArg::Veila => paths.veila,
        ComponentArg::Stasis => paths.stasis,
        ComponentArg::Raffi => paths.raffi,
        ComponentArg::LogNotify => paths.log_notify,
    })
}

fn print_report(report: &ValidationReport) {
    if !report.stdout.is_empty() {
        print!("{}", report.stdout);
        if !report.stdout.ends_with('\n') {
            println!();
        }
    }
    if !report.stderr.is_empty() {
        eprint!("{}", report.stderr);
        if !report.stderr.ends_with('\n') {
            eprintln!();
        }
    }
    if report.truncated {
        eprintln!("dsctl: validator output was truncated");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValidationOutcome {
    Valid,
    Rejected,
    Runtime,
}

fn validation_outcome(report: &ValidationReport) -> ValidationOutcome {
    match report.exit_code {
        Some(0) => ValidationOutcome::Valid,
        Some(1) => ValidationOutcome::Rejected,
        _ => ValidationOutcome::Runtime,
    }
}

fn validator_runtime_error(report: &ValidationReport) -> CliError {
    match report.exit_code {
        Some(code) => failure(format!("validator exited with status {code}")),
        None => failure("validator terminated without an exit status"),
    }
}

fn read_existing_text(path: &Path) -> Result<String, CliError> {
    let Some(bytes) = guard::read_optional(path).map_err(failure)? else {
        return Err(failure(format!(
            "config file does not exist: {}",
            path.display()
        )));
    };
    String::from_utf8(bytes).map_err(|error| failure(format!("{path:?} is not UTF-8: {error}")))
}

fn read_text(path: &Path) -> Result<String, CliError> {
    let bytes = guard::read(path).map_err(failure)?;
    String::from_utf8(bytes).map_err(|error| failure(format!("{path:?} is not UTF-8: {error}")))
}

fn failure(message: impl std::fmt::Display) -> CliError {
    CliError {
        code: 2,
        message: message.to_string(),
    }
}

fn invalid(error: impl std::fmt::Display) -> CliError {
    CliError {
        code: 1,
        message: error.to_string(),
    }
}

struct CliError {
    code: u8,
    message: String,
}
