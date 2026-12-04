#![forbid(unsafe_code)]
//! Headless `dsctl` command implementation.

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use desktop_settings_core::detect::{Component, Detection};
use desktop_settings_core::fs::apply::{self, ApplyError};
use desktop_settings_core::fs::guard;
use desktop_settings_core::paths::{ConfigPaths, PathOverrides};
use desktop_settings_core::prefs::Preferences;
use desktop_settings_core::validate::{
    self, ASHELL_SCHEMA_VERSION, NIRI_TARGET_VERSION, ValidationReport,
};
use desktop_settings_i18n::{Locale, Translator};
use desktop_settings_model::ashell::AshellConfig;
use desktop_settings_model::niri::NiriConfig;
use toml_edit::{DocumentMut, Item, Table, Value};

/// Headless operations for desktop-settings.
#[derive(Debug, Parser)]
#[command(name = "dsctl", version, about)]
pub struct Cli {
    /// Override the interface language (for example `en-US` or `it-IT`).
    #[arg(long, global = true, value_name = "LANG")]
    pub lang: Option<String>,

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
    },
    /// Validate one component config with its installed validator.
    Validate {
        component: ComponentArg,
        /// Override the config path.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
    },
    /// Set one TOML field, validate, back up, and apply.
    Set {
        component: ComponentArg,
        /// Dotted TOML path, for example `settings.max_volume`.
        #[arg(long, value_name = "PATH")]
        path: String,
        /// TOML value, for example `150`, `"Bottom"`, or `[ "a", "b" ]`.
        #[arg(long, value_name = "TOML")]
        value: String,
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
    /// Read or write the stored interface language.
    Preferences {
        /// Set the language, for example `en-US` or `it-IT`.
        #[arg(long, value_name = "LANG")]
        lang: Option<String>,
    },
    /// Show version, schema, and detected binaries.
    About,
}

/// Component argument accepted by subcommands.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ComponentArg {
    Ashell,
    Niri,
}

impl From<ComponentArg> for Component {
    fn from(value: ComponentArg) -> Self {
        match value {
            ComponentArg::Ashell => Self::Ashell,
            ComponentArg::Niri => Self::Niri,
        }
    }
}

/// Run the CLI with the process arguments.
pub fn run() -> ExitCode {
    let cli = Cli::parse();
    match execute(cli) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("dsctl: {}", error.message);
            ExitCode::from(error.code)
        }
    }
}

fn execute(cli: Cli) -> Result<ExitCode, CliError> {
    let lc_messages = env::var("LC_MESSAGES").ok();
    let lang = env::var("LANG").ok();
    let locale = Locale::resolve(cli.lang.as_deref(), lc_messages.as_deref(), lang.as_deref());
    let translator = Translator::new(locale).map_err(failure)?;

    match cli.command {
        Command::Detect => {
            print_detection(&Detection::detect(), &translator);
            Ok(ExitCode::SUCCESS)
        }
        Command::Show { component, config } => {
            print_values(component, config.as_deref())?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Validate { component, config } => validate_component(component, config.as_deref()),
        Command::Set {
            component,
            path,
            value,
            config,
            overwrite,
        } => set_component(component, &path, &value, config.as_deref(), overwrite),
        Command::Reset {
            component,
            config,
            overwrite,
        } => reset_component(component, config.as_deref(), overwrite),
        Command::Preferences { lang } => preferences(lang.as_deref()),
        Command::About => {
            print_about();
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn print_detection(detection: &Detection, translator: &Translator) {
    let available = translator.text("status-available");
    let missing = translator.text("status-missing");
    println!(
        "ashell: {}",
        detection
            .ashell
            .as_deref()
            .map_or_else(|| missing.clone(), |path| path.display().to_string())
    );
    println!(
        "ashell-validate: {}",
        detection
            .ashell_validate
            .as_deref()
            .map_or_else(|| missing.clone(), |path| path.display().to_string())
    );
    println!(
        "ashell available: {}",
        if detection.is_available(Component::Ashell) {
            available.clone()
        } else {
            missing.clone()
        }
    );
    println!(
        "niri: {}",
        detection
            .niri
            .as_deref()
            .map_or_else(|| missing.clone(), |path| path.display().to_string())
    );
    println!(
        "niri available: {}",
        if detection.is_available(Component::Niri) {
            available
        } else {
            missing
        }
    );
}

fn print_values(component: ComponentArg, config: Option<&Path>) -> Result<(), CliError> {
    let paths = resolve_paths(component, config)?;
    let path = match component {
        ComponentArg::Ashell => &paths.ashell,
        ComponentArg::Niri => &paths.niri,
    };
    let source = read_text(path)?;
    match component {
        ComponentArg::Ashell => {
            let config = AshellConfig::parse(source).map_err(invalid)?;
            let rendered = toml::to_string_pretty(config.values()).map_err(invalid)?;
            print!("{rendered}");
        }
        ComponentArg::Niri => {
            let config = NiriConfig::parse(source).map_err(invalid)?;
            let rendered = serde_json::to_string_pretty(config.values()).map_err(invalid)?;
            println!("{rendered}");
        }
    }
    Ok(())
}

fn validate_component(
    component: ComponentArg,
    config: Option<&Path>,
) -> Result<ExitCode, CliError> {
    let paths = resolve_paths(component, config)?;
    let detection = Detection::detect();
    let report = match component {
        ComponentArg::Ashell => {
            let binary = detection
                .ashell_validate
                .ok_or_else(|| failure("ashell-validate not found on PATH"))?;
            let source = read_text(&paths.ashell)?;
            validate::validate_ashell(&binary, source.as_bytes()).map_err(failure)?
        }
        ComponentArg::Niri => {
            let binary = detection
                .niri
                .ok_or_else(|| failure("niri not found on PATH"))?;
            let source = read_text(&paths.niri)?;
            validate::validate_niri(&binary, source.as_bytes()).map_err(failure)?
        }
    };
    print_report(&report);
    Ok(if report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn set_component(
    component: ComponentArg,
    path: &str,
    value: &str,
    config: Option<&Path>,
    overwrite: bool,
) -> Result<ExitCode, CliError> {
    if matches!(component, ComponentArg::Niri) {
        return Err(failure("set is not implemented for niri yet"));
    }
    let config_path = config_path(component, config)?;
    let original = guard::read(&config_path).map_err(failure)?;
    let source = String::from_utf8(original.clone())
        .map_err(|error| failure(format!("{config_path:?} is not UTF-8: {error}")))?;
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
    set_path(document.as_table_mut(), &parts, value)?;
    let proposed = document.to_string().into_bytes();
    apply_proposed(component, &config_path, &original, &proposed, overwrite)
}

fn set_path(table: &mut Table, parts: &[&str], value: Value) -> Result<(), CliError> {
    if parts.len() == 1 {
        if let Some(item) = table.get_mut(parts[0]) {
            *item = Item::Value(value);
        } else {
            table.insert(parts[0], Item::Value(value));
        }
        return Ok(());
    }
    if table.get(parts[0]).is_none() {
        table.insert(parts[0], Item::Table(Table::new()));
    }
    let item = table
        .get_mut(parts[0])
        .ok_or_else(|| failure("cannot create TOML path"))?;
    let child = item
        .as_table_mut()
        .ok_or_else(|| failure(format!("{} is not a table", parts[0])))?;
    set_path(child, &parts[1..], value)
}

fn reset_component(
    component: ComponentArg,
    config: Option<&Path>,
    overwrite: bool,
) -> Result<ExitCode, CliError> {
    if matches!(component, ComponentArg::Niri) {
        return Err(failure("reset is not implemented for niri yet"));
    }
    let config_path = config_path(component, config)?;
    let original = guard::read(&config_path).map_err(failure)?;
    apply_proposed(component, &config_path, &original, b"", overwrite)
}

fn apply_proposed(
    component: ComponentArg,
    path: &Path,
    original: &[u8],
    proposed: &[u8],
    overwrite: bool,
) -> Result<ExitCode, CliError> {
    let report = validate_bytes(component, proposed).map_err(failure)?;
    if !report.is_valid() {
        print_report(&report);
        return Ok(ExitCode::from(1));
    }
    let report_for_apply = report.clone();
    match apply::apply(path, original, proposed, overwrite, move |_| {
        Ok(report_for_apply)
    }) {
        Ok(_) => {
            println!("applied {}", path.display());
            Ok(ExitCode::SUCCESS)
        }
        Err(ApplyError::ValidationRejected(report)) => {
            print_report(&report);
            Ok(ExitCode::from(1))
        }
        Err(ApplyError::ExternalChange) => Err(failure(
            "configuration changed on disk; rerun with --overwrite to replace it",
        )),
        Err(error) => Err(failure(error)),
    }
}

fn validate_bytes(component: ComponentArg, content: &[u8]) -> Result<ValidationReport, String> {
    let detection = Detection::detect();
    match component {
        ComponentArg::Ashell => {
            let validator = detection
                .ashell_validate
                .ok_or_else(|| "ashell-validate not found on PATH".to_owned())?;
            validate::validate_ashell(&validator, content).map_err(|error| error.to_string())
        }
        ComponentArg::Niri => {
            let niri = detection
                .niri
                .ok_or_else(|| "niri not found on PATH".to_owned())?;
            validate::validate_niri(&niri, content).map_err(|error| error.to_string())
        }
    }
}

fn preferences(lang: Option<&str>) -> Result<ExitCode, CliError> {
    let paths = ConfigPaths::resolve(&PathOverrides::default()).map_err(failure)?;
    if let Some(lang) = lang {
        let locale = Locale::from_tag(lang)
            .ok_or_else(|| failure(format!("unsupported language: {lang}")))?;
        Preferences {
            language: Some(locale.tag().to_owned()),
        }
        .save(&paths.preferences)
        .map_err(failure)?;
    }
    let preferences = Preferences::load(&paths.preferences).map_err(failure)?;
    println!(
        "{}",
        preferences
            .language
            .as_deref()
            .unwrap_or(Locale::EnUs.tag())
    );
    Ok(ExitCode::SUCCESS)
}

fn print_about() {
    println!("dsctl {}", env!("CARGO_PKG_VERSION"));
    println!("ashell schema: {ASHELL_SCHEMA_VERSION}");
    println!("niri target: {NIRI_TARGET_VERSION}");
    let detection = Detection::detect();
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

fn config_path(component: ComponentArg, config: Option<&Path>) -> Result<PathBuf, CliError> {
    let paths = resolve_paths(component, config)?;
    Ok(match component {
        ComponentArg::Ashell => paths.ashell,
        ComponentArg::Niri => paths.niri,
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

fn resolve_paths(component: ComponentArg, config: Option<&Path>) -> Result<ConfigPaths, CliError> {
    let overrides = match component {
        ComponentArg::Ashell => PathOverrides {
            ashell: config.map(Path::to_path_buf),
            niri: None,
        },
        ComponentArg::Niri => PathOverrides {
            ashell: None,
            niri: config.map(Path::to_path_buf),
        },
    };
    ConfigPaths::resolve(&overrides).map_err(failure)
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
