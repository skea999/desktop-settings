//! Application state and the Elm update/view cycle.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::env;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use desktop_settings_core::applications::{self, DesktopApp};
use desktop_settings_core::detect::{Component, Detection};
use desktop_settings_core::fs::apply::{self, ApplyError, ApplyOutcome};
use desktop_settings_core::fs::guard;
use desktop_settings_core::paths::{ConfigPaths, PathOverrides, SETTINGS_CONFIG};
use desktop_settings_core::prefs::Preferences;
use desktop_settings_core::privilege::{self, PrivilegedComponent};
use desktop_settings_core::subprocess::{self, Limits};
use desktop_settings_core::system_config::{self, Feature, SystemConfig};
use desktop_settings_core::theming::{
    self, ApplyOutcome as ThemingOutcome, ThemeApplyReport, ThemeSnapshot, ThemingStatus,
    ThemingTarget, WindowButtons,
};
use desktop_settings_core::validate::{
    self, ASHELL_SCHEMA_VERSION, NIRI_TARGET_VERSION, ValidationReport,
};
use desktop_settings_core::wallpaper::{self, ResizeMode};
use desktop_settings_i18n::{Locale, Translator};
use desktop_settings_model::TomlRenderCache;
use desktop_settings_model::ashell::{
    self, AshellConfig, AshellValues, CustomButton, CustomModule,
};
use desktop_settings_model::greetd::{self, GreetdConfig, GreetdValues};
use desktop_settings_model::log_notify::{
    self, LogNotifyConfig, LogNotifyValues, Source as LogNotifySource, Urgency as LogNotifyUrgency,
};
use desktop_settings_model::mimeapps::{self, MimeappsConfig, MimeappsValues, ROLES};
use desktop_settings_model::niri::{
    self, NiriAnimation, NiriBindAction, NiriBindArg, NiriConfig, NiriEnvVar, NiriHotCorners,
    NiriKeybind, NiriLayerRule, NiriLayoutPart, NiriOutput, NiriPosition, NiriRecentWindowAction,
    NiriRecentWindowBind, NiriRecentWindowFilter, NiriRecentWindowScope, NiriRuleMatch,
    NiriRuleSize, NiriSpawn, NiriValues, NiriVrr, NiriWindowRule, NiriWorkspace,
};
use desktop_settings_model::raffi::{self, RaffiConfig, RaffiValues};
use desktop_settings_model::regreet::{self, RegreetConfig, RegreetValues};
use desktop_settings_model::stasis::{
    self, StasisAction, StasisConfig, StasisDefaults, StasisPattern, StasisProfile, StasisValues,
    valid_action_name, valid_profile_name,
};
use desktop_settings_model::veila::{self, Color, VeilaConfig, VeilaValues};
use iced::widget::{
    button, checkbox, column, container, row, scrollable, space, svg, text, tooltip,
};
use iced::{Alignment, Element, Fill, Length, Size, Subscription, Task, Theme, window};
use iced_headerbar::{
    Gtk4Appearance, HeaderBar, WindowButton, WindowButtonLayout, read_gtk4_appearance,
};
use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::cli::Args;
use iced_gtk_theme as theme;

const DRAFT_DEBOUNCE_INTERVAL: Duration = Duration::from_millis(120);
const NIRI_VERSION_TIMEOUT: Duration = Duration::from_secs(2);
const NIRI_VERSION_OUTPUT_LIMIT: usize = 8 * 1024;
const AWWW_PICKER_LIMIT: usize = 400;
const AWWW_PICKER_SCAN_LIMIT: usize = 4096;
const VALIDATION_DEPENDENCY_MAX_FILES: usize = 64;
const VALIDATION_DEPENDENCY_MAX_FILE_BYTES: usize = 128 * 1024;
const VALIDATION_DEPENDENCY_MAX_TOTAL_BYTES: usize = 512 * 1024;
const CHILD_MIN_WIDTH: f32 = 260.0;
const CHILD_MIN_HEIGHT: f32 = 160.0;
const MAIN_WINDOW_WIDTH: f32 = 1080.0;
const MAIN_WINDOW_HEIGHT: f32 = 720.0;
const MAIN_MIN_WIDTH: f32 = 640.0;
const MAIN_MIN_HEIGHT: f32 = 480.0;
/// Wayland application id / X11 WM_CLASS matching the desktop entry and icon.
const APP_ID: &str = "desktop-settings";
const RAIL_BREAKPOINT_WIDTH: f32 = 900.0;
const STACK_BREAKPOINT_WIDTH: f32 = 760.0;
const SIDEBAR_WIDTH: f32 = 244.0;
const NAV_RAIL_WIDTH: f32 = 64.0;
const CONTENT_MAX_WIDTH: f32 = 1040.0;

const ICON_BRAND: &[u8] = include_bytes!("../../assets/icons/nav/brand.svg");
const ICON_OVERVIEW: &[u8] = include_bytes!("../../assets/icons/nav/overview.svg");
const ICON_ASHELL: &[u8] = include_bytes!("../../assets/icons/nav/ashell.svg");
const ICON_NIRI: &[u8] = include_bytes!("../../assets/icons/nav/niri.svg");
const ICON_GREETD: &[u8] = include_bytes!("../../assets/icons/nav/greetd.svg");
const ICON_REGREET: &[u8] = include_bytes!("../../assets/icons/nav/regreet.svg");
const ICON_VEILA: &[u8] = include_bytes!("../../assets/icons/nav/veila.svg");
const ICON_STASIS: &[u8] = include_bytes!("../../assets/icons/nav/stasis.svg");
const ICON_RAFFI: &[u8] = include_bytes!("../../assets/icons/nav/raffi.svg");
const ICON_LOG_NOTIFY: &[u8] = include_bytes!("../../assets/icons/nav/log_notify.svg");
const ICON_AWWW: &[u8] = include_bytes!("../../assets/icons/nav/awww.svg");
const ICON_AWWW_SESSION: &[u8] = include_bytes!("../../assets/icons/nav/awww_session.svg");
const ICON_THEMING: &[u8] = include_bytes!("../../assets/icons/nav/theming.svg");
const ICON_APPS: &[u8] = include_bytes!("../../assets/icons/nav/apps.svg");
const ICON_SETTINGS: &[u8] = include_bytes!("../../assets/icons/nav/settings.svg");
const ICON_REFRESH: &[u8] = include_bytes!("../../assets/icons/nav/refresh.svg");
const ICON_ABOUT: &[u8] = include_bytes!("../../assets/icons/nav/about.svg");
const ICON_PREFERENCES: &[u8] = include_bytes!("../../assets/icons/nav/preferences.svg");
const ICON_QUIT: &[u8] = include_bytes!("../../assets/icons/nav/quit.svg");

fn themed_icon(icon: &'static [u8], selected: bool, size: f32) -> Element<'static, Message> {
    svg(svg::Handle::from_memory(icon))
        .width(size)
        .height(size)
        .style(move |palette_theme: &Theme, _| svg::Style {
            color: Some(if selected {
                palette_theme.palette().primary
            } else {
                theme::muted_text_color(palette_theme)
            }),
        })
        .into()
}

macro_rules! parsed_value {
    ($error:ident, $parser:path, $value:expr, $name:expr) => {
        match $parser($value, $name) {
            Ok(parsed) => parsed,
            Err(message) => {
                *$error = Some(message);
                return;
            }
        }
    };
}

/// Start the iced daemon. A daemon is used because child windows are a core
/// feature; the app still runs as one process with no background service.
pub fn run(args: Args) -> iced::Result {
    iced::daemon(move || App::new(args.clone()), App::update, App::view)
        .title(App::window_title)
        .theme(App::theme)
        .style(|_, theme| iced::theme::Style {
            background_color: iced::Color::TRANSPARENT,
            text_color: theme.palette().text,
        })
        .subscription(App::subscription)
        .run()
}

/// Responsive layout mode selected from the main-window width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Wide,
    Compact,
    Narrow,
}

/// Select the responsive layout mode for `width` logical pixels.
#[doc(hidden)]
#[must_use]
pub fn layout_mode_for_width(width: f32) -> LayoutMode {
    if width < STACK_BREAKPOINT_WIDTH {
        LayoutMode::Narrow
    } else if width < RAIL_BREAKPOINT_WIDTH {
        LayoutMode::Compact
    } else {
        LayoutMode::Wide
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavGroup {
    Main,
    Footer,
}

struct NavEntry {
    label: String,
    icon: &'static [u8],
    selected: bool,
    message: Message,
    group: NavGroup,
}

fn platform_specific() -> window::settings::PlatformSpecific {
    #[cfg(target_os = "linux")]
    {
        window::settings::PlatformSpecific {
            application_id: APP_ID.to_owned(),
            ..window::settings::PlatformSpecific::default()
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        window::settings::PlatformSpecific::default()
    }
}

fn main_window_settings(appearance: &Gtk4Appearance) -> window::Settings {
    window::Settings {
        size: Size::new(MAIN_WINDOW_WIDTH, MAIN_WINDOW_HEIGHT),
        min_size: Some(Size::new(MAIN_MIN_WIDTH, MAIN_MIN_HEIGHT)),
        decorations: false,
        transparent: true,
        exit_on_close_request: false,
        closeable: appearance.buttons.contains(WindowButton::Close),
        minimizable: appearance.buttons.contains(WindowButton::Minimize),
        platform_specific: platform_specific(),
        ..window::Settings::default()
    }
}

fn child_window_settings(appearance: &Gtk4Appearance, size: (f32, f32)) -> window::Settings {
    window::Settings {
        size: Size::new(size.0, size.1),
        min_size: Some(Size::new(CHILD_MIN_WIDTH, CHILD_MIN_HEIGHT)),
        decorations: false,
        transparent: true,
        exit_on_close_request: false,
        closeable: appearance.buttons.contains(WindowButton::Close),
        minimizable: appearance.buttons.contains(WindowButton::Minimize),
        platform_specific: platform_specific(),
        ..window::Settings::default()
    }
}

/// Main-window settings builder, exposed for tests.
#[doc(hidden)]
#[must_use]
pub fn main_window_settings_for_test(appearance: &Gtk4Appearance) -> window::Settings {
    main_window_settings(appearance)
}

/// Child-window settings builder, exposed for tests.
#[doc(hidden)]
#[must_use]
pub fn child_window_settings_for_test(
    appearance: &Gtk4Appearance,
    size: (f32, f32),
) -> window::Settings {
    child_window_settings(appearance, size)
}

fn styled_input<'a>(placeholder: &str, value: &str) -> iced::widget::TextInput<'a, Message> {
    iced::widget::text_input(placeholder, value)
        .style(theme::input_style)
        .padding([7, 10])
}

fn styled_pick_list<'a, T, L, V>(
    options: L,
    selected: Option<V>,
    on_selected: impl Fn(T) -> Message + 'a,
) -> iced::widget::PickList<'a, T, L, V, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
{
    iced::widget::pick_list(options, selected, on_selected).style(theme::pick_list_style)
}

#[derive(Debug, Clone, Default)]
struct ThemingState {
    status: Option<ThemingStatus>,
    snapshot: Option<ThemeSnapshot>,
    report: Option<ThemeApplyReport>,
    error: Option<String>,
    notice: Option<String>,
    window_buttons: WindowButtons,
    window_buttons_baseline: WindowButtons,
    window_buttons_edit_generation: u64,
    pending_apply: Option<u64>,
    refresh_pending: bool,
}

#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct ThemingData {
    status: Option<ThemingStatus>,
    snapshot: Option<ThemeSnapshot>,
    error: Option<String>,
    appearance: Gtk4Appearance,
}

impl ThemingData {
    /// Build theming data with an explicit appearance for test seams.
    #[doc(hidden)]
    #[must_use]
    pub fn for_test(
        status: Option<ThemingStatus>,
        snapshot: Option<ThemeSnapshot>,
        error: Option<String>,
        appearance: Gtk4Appearance,
    ) -> Self {
        Self {
            status,
            snapshot,
            error,
            appearance,
        }
    }

    /// Appearance carried by this theming data, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn appearance_for_test(&self) -> &Gtk4Appearance {
        &self.appearance
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickerTarget {
    Wallpaper,
    Session,
}

#[derive(Debug, Clone)]
struct PickerState {
    target: PickerTarget,
    dir: PathBuf,
    entries: Vec<PathBuf>,
    dirs: BTreeSet<PathBuf>,
    generation: u64,
}

#[derive(Debug, Clone)]
struct SettingsState {
    path: PathBuf,
    source: String,
    original: Vec<u8>,
    config: SystemConfig,
    draft: SystemConfig,
    load_error: Option<String>,
    pending: Option<u64>,
    notice: Option<String>,
    error: Option<String>,
}

impl SettingsState {
    fn load(path: &Path) -> Self {
        match system_config::load_file(path) {
            Ok(loaded) => Self {
                path: path.to_path_buf(),
                original: loaded.source.clone().into_bytes(),
                source: loaded.source,
                draft: loaded.config.clone(),
                config: loaded.config,
                load_error: None,
                pending: None,
                notice: None,
                error: None,
            },
            Err(error) => Self {
                path: path.to_path_buf(),
                source: String::new(),
                original: Vec::new(),
                config: SystemConfig::defaults(),
                draft: SystemConfig::defaults(),
                load_error: Some(error.to_string()),
                pending: None,
                notice: None,
                error: None,
            },
        }
    }

    fn dirty(&self) -> bool {
        self.load_error.is_none() && self.draft != self.config
    }
}

pub struct App {
    args: Args,
    detection: Detection,
    section: Section,
    windows: BTreeMap<window::Id, WindowKind>,
    main_window: Option<window::Id>,
    paths: Result<ConfigPaths, desktop_settings_core::paths::PathError>,
    settings: SettingsState,
    home: Option<PathBuf>,
    theming: ThemingState,
    system_appearance: Gtk4Appearance,
    resolved_theme: Theme,
    appearance_fingerprint: Option<AppearanceFingerprint>,
    appearance_generation: u64,
    appearance_refresh_generation: Option<u64>,
    appearance_refresh_fingerprint: Option<(u64, AppearanceFingerprint)>,
    appearance_refresh_queued: bool,
    appearance_apply_count: u64,
    appearance_config_home: Option<PathBuf>,
    window_maximized: BTreeMap<window::Id, bool>,
    main_window_width: f32,
    locale: Locale,
    translator: Translator,
    editors: BTreeMap<Component, EditorState>,
    ashell_form: Option<AshellForm>,
    niri_form: Option<NiriForm>,
    greetd_form: Option<GreetdForm>,
    log_notify_form: Option<LogNotifyForm>,
    regreet_form: Option<RegreetForm>,
    veila_form: Option<VeilaForm>,
    stasis_form: Option<StasisForm>,
    raffi_form: Option<RaffiForm>,
    preferences: Preferences,
    awww_resize_error: Option<String>,
    awww_path: String,
    awww_pickers: BTreeMap<window::Id, PickerState>,
    awww_picker: Option<window::Id>,
    awww_pending_pickers: VecDeque<PickerState>,
    awww_scan_generation: u64,
    awww_notice: Option<String>,
    awww_error: Option<String>,
    pending_awww: Option<PendingAwww>,
    overwrite_payloads: BTreeMap<window::Id, Option<PendingAwww>>,
    awww_session_path: String,
    awww_session_notice: Option<String>,
    awww_session_error: Option<String>,
    awww_session_pending: Option<AwwwSessionRequest>,
    awww_session_payloads: BTreeMap<window::Id, AwwwSessionRequest>,
    apps_write_pending: Option<u64>,
    apps_load_pending: Option<u64>,
    apps_cache: Option<AppsCache>,
    apps_cache_revision: u64,
    apps_load_revision: u64,
    apps_cache_loads: u64,
    apps_index_builds: u64,
    apps_mime_refreshes: u64,
    apps_roots: Option<(Option<PathBuf>, Vec<PathBuf>)>,
    apps_search: String,
    apps_page: usize,
    apps_notice: Option<String>,
    apps_error: Option<String>,
    apps_error_origin: Option<AppsErrorOrigin>,
    niri_version: Option<String>,
    niri_version_generation: u64,
    niri_version_probe: Option<(PathBuf, u64)>,
    niri_version_timeout: Duration,
    awww_timeout: Duration,
    validation: Option<ValidationState>,
    validations: BTreeMap<Component, ValidationState>,
    validation_cache: BTreeMap<Component, ValidationCacheEntry>,
    validation_dependency_reads: u64,
    pending_operations: BTreeMap<Component, PendingOperation>,
    next_operation_id: u64,
    operation_runtime: OperationRuntime,
    draft_render_pending: BTreeSet<Component>,
    draft_edit_generation: u64,
    draft_render_count: BTreeMap<Component, u64>,
    form_cache_builds: BTreeMap<Component, u64>,
    custom_module_generation: u64,
    detection_generation: u64,
    theming_data_generation: u64,
    in_raw_commit: bool,
    shutdown_refused: bool,
}

type OperationJob = Box<dyn FnOnce() -> Message + Send + 'static>;

struct QueuedOperation {
    job: OperationJob,
    fallback: Message,
}

enum OperationRuntime {
    Iced,
    TestInline,
    TestManual {
        jobs: VecDeque<QueuedOperation>,
    },
    TestThreaded {
        receivers: VecDeque<Receiver<Message>>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum PendingPhase {
    Validating,
    Applying,
    Runtime,
}

#[derive(Debug, Clone)]
struct PendingOperation {
    id: u64,
    phase: PendingPhase,
}

#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct ApplyContext {
    path: PathBuf,
    original: Vec<u8>,
    overwrite: bool,
    request: ApplyRequest,
}

#[derive(Debug, Clone)]
enum ApplyRequest {
    User,
    Overwrite,
    AwwwApply {
        awww: PathBuf,
        image: PathBuf,
        resize: ResizeMode,
    },
    AwwwRemove,
    AwwwConfirm {
        awww: PathBuf,
        image: PathBuf,
        resize: ResizeMode,
    },
    RaffiAddon {
        draft: Vec<u8>,
        toggled: Vec<u8>,
        dirty: bool,
        notice: Option<String>,
    },
}

impl ApplyRequest {
    fn requires_apply(&self) -> bool {
        matches!(
            self,
            Self::AwwwApply { .. } | Self::AwwwRemove | Self::AwwwConfirm { .. }
        )
    }
}

#[derive(Debug, Clone)]
enum PendingAwww {
    Apply {
        awww: PathBuf,
        image: PathBuf,
        resize: ResizeMode,
    },
    Remove,
}

#[derive(Debug, Clone)]
struct AwwwSessionRequest {
    image: PathBuf,
    resize: ResizeMode,
}

#[doc(hidden)]
#[derive(Debug, Clone)]
pub enum ApplyJobResult {
    Applied(ApplyOutcome),
    ExternalChange,
    Failed(String),
}

#[doc(hidden)]
#[derive(Debug, Clone)]
pub enum ValidationFailure {
    MissingBinary(&'static str),
    Message(String),
}

#[doc(hidden)]
#[derive(Debug, Clone)]
pub enum ValidationPurpose {
    Validate,
    Apply(ApplyContext),
}

#[doc(hidden)]
#[derive(Debug, Clone)]
pub enum AppsApplyResult {
    Applied(ApplyOutcome),
    ExternalChange,
    Failed(String),
    NotUtf8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppsErrorOrigin {
    Load,
    Write,
}

#[derive(Debug, Clone, Default)]
struct AppsIndex {
    apps: Vec<DesktopApp>,
    by_id: HashMap<String, usize>,
    all_ids: Arc<[String]>,
    mime_options: BTreeMap<String, Arc<[String]>>,
    role_options: Vec<Arc<[String]>>,
}

impl AppsIndex {
    fn build(apps: Vec<DesktopApp>) -> Self {
        let mut by_id = HashMap::with_capacity(apps.len());
        for (index, app) in apps.iter().enumerate() {
            by_id.entry(app.id.clone()).or_insert(index);
        }
        let mut all_ids: Vec<String> = apps.iter().map(|app| app.id.clone()).collect();
        all_ids.sort();
        all_ids.dedup();
        let all_ids: Arc<[String]> = Arc::from(all_ids);
        let mut mime_ids: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for (index, app) in apps.iter().enumerate() {
            for mime in &app.mime_types {
                mime_ids.entry(mime.clone()).or_default().insert(index);
            }
        }
        let mime_options = mime_ids
            .into_iter()
            .map(|(mime, indices)| {
                let mut ids: Vec<String> = indices
                    .into_iter()
                    .map(|index| apps[index].id.clone())
                    .collect();
                ids.sort();
                ids.dedup();
                (mime, Arc::from(ids))
            })
            .collect();
        let role_options = ROLES
            .iter()
            .map(|(_, keys)| {
                let key_set: BTreeSet<&str> = keys.iter().copied().collect();
                let mut ids = BTreeSet::new();
                for app in &apps {
                    if app
                        .mime_types
                        .iter()
                        .any(|mime| key_set.contains(mime.as_str()))
                    {
                        ids.insert(app.id.clone());
                    }
                }
                Arc::from(ids.into_iter().collect::<Vec<_>>())
            })
            .collect();
        Self {
            apps,
            by_id,
            all_ids,
            mime_options,
            role_options,
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Default)]
pub struct AppsCache {
    index: Arc<AppsIndex>,
    values: MimeappsValues,
    roles: Vec<AppsRoleRow>,
    mime_rows: Vec<AppsMimeRow>,
    filtered: Vec<usize>,
}

#[derive(Debug, Clone, Default)]
struct AppsRoleRow {
    current: Option<String>,
    options: Arc<[String]>,
}

#[derive(Debug, Clone, Default)]
struct AppsMimeRow {
    mime: String,
    lower: String,
    is_default: bool,
    current: Option<String>,
    options: Arc<[String]>,
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppsViewSnapshot {
    pub role_current: Vec<Option<String>>,
    pub role_options: Vec<Vec<String>>,
    pub filtered_mimes: Vec<String>,
    pub page_mimes: Vec<String>,
    pub page_current: Vec<Option<String>>,
    pub page_options: Vec<Vec<String>>,
    pub page: usize,
    pub pages: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ValidatorIdentity {
    path: Option<PathBuf>,
    fingerprint: Option<(u64, u64, u64, i64, i64, i64, i64)>,
}

struct ValidationCompletion {
    result: Result<ValidationReport, ValidationFailure>,
    fingerprint: ValidationFingerprint,
    fingerprint_stable: bool,
}

#[doc(hidden)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationFingerprint {
    validator: ValidatorIdentity,
    dependencies: u64,
    dependencies_complete: bool,
}

#[derive(Debug, Clone)]
struct ValidationCacheEntry {
    component: Component,
    draft: Vec<u8>,
    detection: Detection,
    validator: ValidatorIdentity,
    dependencies: u64,
    report: ValidationReport,
}

#[derive(Debug, Clone)]
struct ValidationCacheCandidate {
    validator: ValidatorIdentity,
    dependencies: u64,
    report: ValidationReport,
}

fn validator_identity(component: Component, detection: &Detection) -> ValidatorIdentity {
    let path = detection.validator(component).map(Path::to_path_buf);
    let fingerprint = path.as_deref().and_then(|path| {
        let metadata = std::fs::metadata(path).ok()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            Some((
                metadata.dev(),
                metadata.ino(),
                metadata.len(),
                metadata.mtime(),
                metadata.mtime_nsec(),
                metadata.ctime(),
                metadata.ctime_nsec(),
            ))
        }
        #[cfg(not(unix))]
        {
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |duration| duration.as_nanos() as u64);
            Some((0, 0, metadata.len(), modified as i64, 0, 0, 0))
        }
    });
    ValidatorIdentity { path, fingerprint }
}

impl AppsCache {
    fn build(apps: Vec<DesktopApp>, values: MimeappsValues, search: &str) -> Self {
        let mut cache = Self {
            index: Arc::new(AppsIndex::build(apps)),
            values: MimeappsValues::default(),
            roles: Vec::new(),
            mime_rows: Vec::new(),
            filtered: Vec::new(),
        };
        cache.refresh_mime(values, search);
        cache
    }

    fn refresh_mime(&mut self, values: MimeappsValues, search: &str) {
        self.values = values;
        self.rebuild_rows(search);
    }

    fn rebuild_rows(&mut self, search: &str) {
        let index = Arc::clone(&self.index);
        let roles = ROLES
            .iter()
            .enumerate()
            .map(|(role_index, (_, keys))| {
                let current_set: BTreeSet<&str> = keys
                    .iter()
                    .filter_map(|key| self.values.defaults.get(*key))
                    .filter_map(|desktop| desktop.first().map(String::as_str))
                    .collect();
                let current = (current_set.len() == 1).then(|| {
                    current_set
                        .into_iter()
                        .next()
                        .expect("one value")
                        .to_owned()
                });
                let base = index.role_options.get(role_index);
                let options = merged_app_options(base, current.as_deref(), &index.all_ids);
                AppsRoleRow { current, options }
            })
            .collect();
        let mut types: BTreeSet<String> = self.values.defaults.keys().cloned().collect();
        types.extend(index.mime_options.keys().cloned());
        let mime_rows = types
            .into_iter()
            .map(|mime| {
                let current = self
                    .values
                    .defaults
                    .get(&mime)
                    .and_then(|desktop| desktop.first())
                    .cloned();
                let base = index.mime_options.get(&mime);
                let options = merged_app_options(base, current.as_deref(), &index.all_ids);
                AppsMimeRow {
                    lower: mime.to_lowercase(),
                    is_default: self.values.defaults.contains_key(&mime),
                    mime,
                    current,
                    options,
                }
            })
            .collect();
        self.roles = roles;
        self.mime_rows = mime_rows;
        self.apply_search(search);
    }

    fn apply_search(&mut self, search: &str) {
        let search = search.to_lowercase();
        self.filtered = self
            .mime_rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                let matches = if search.is_empty() {
                    row.is_default
                } else {
                    row.lower.contains(&search)
                };
                matches.then_some(index)
            })
            .collect();
    }

    fn page_slice(&self, page: usize) -> (usize, usize, usize, usize) {
        let (start, end, pages) = page_bounds(self.filtered.len(), page, 50);
        let current = page.min(pages.saturating_sub(1));
        (start, end, pages, current)
    }
}

fn merged_app_options(
    base: Option<&Arc<[String]>>,
    current: Option<&str>,
    all_ids: &Arc<[String]>,
) -> Arc<[String]> {
    let slice: &[String] = base.map_or(&[], |options| options.as_ref());
    if let Some(current) = current {
        if base.is_some_and(|options| {
            options
                .binary_search_by(|id| id.as_str().cmp(current))
                .is_ok()
        }) {
            return Arc::clone(base.expect("checked base"));
        }
        let mut options = slice.to_vec();
        let position = options
            .binary_search_by(|id| id.as_str().cmp(current))
            .unwrap_or_else(|position| position);
        options.insert(position, current.to_owned());
        Arc::from(options)
    } else if slice.is_empty() {
        Arc::clone(all_ids)
    } else {
        Arc::clone(base.expect("non-empty slice has base"))
    }
}

#[derive(Debug, Clone)]
struct AshellForm {
    baseline: AshellConfig,
    values: AshellValues,
    render_cache: TomlRenderCache,
    error: Option<String>,
    raw: BTreeMap<String, (AshellField, String)>,
    raw_dirty: BTreeSet<String>,
    raw_error: bool,
}

#[derive(Debug, Clone)]
struct NiriForm {
    baseline: NiriConfig,
    values: NiriValues,
    error: Option<String>,
    raw_main: BTreeMap<String, (NiriField, String)>,
    raw_dirty_main: BTreeSet<String>,
    raw_spawn: BTreeMap<usize, String>,
    raw_dirty_spawn: BTreeSet<usize>,
    raw_bind_actions: BTreeMap<usize, String>,
    raw_dirty_bind_actions: BTreeSet<usize>,
    raw_window_rules: BTreeMap<(usize, NiriWindowRuleField), String>,
    raw_dirty_window_rules: BTreeSet<(usize, NiriWindowRuleField)>,
    raw_layer_rules: BTreeMap<(usize, NiriLayerRuleField), String>,
    raw_dirty_layer_rules: BTreeSet<(usize, NiriLayerRuleField)>,
    raw_outputs: BTreeMap<(usize, NiriOutputField), String>,
    raw_dirty_outputs: BTreeSet<(usize, NiriOutputField)>,
    raw_output_layouts: BTreeMap<(usize, NiriLayoutField), String>,
    raw_dirty_output_layouts: BTreeSet<(usize, NiriLayoutField)>,
    raw_workspace_layouts: BTreeMap<(usize, NiriLayoutField), String>,
    raw_dirty_workspace_layouts: BTreeSet<(usize, NiriLayoutField)>,
    raw_error: bool,
}

impl NiriForm {
    fn has_raw_entries(&self) -> bool {
        !self.raw_main.is_empty()
            || !self.raw_spawn.is_empty()
            || !self.raw_bind_actions.is_empty()
            || !self.raw_window_rules.is_empty()
            || !self.raw_layer_rules.is_empty()
            || !self.raw_outputs.is_empty()
            || !self.raw_output_layouts.is_empty()
            || !self.raw_workspace_layouts.is_empty()
    }

    fn invalidate_raw_main_fields(&mut self, fields: &[NiriField]) {
        for field in fields {
            let key = niri_raw_key(*field);
            self.raw_main.remove(&key);
            self.raw_dirty_main.remove(&key);
        }
    }

    fn invalidate_raw_main_matching(&mut self, predicate: impl Fn(NiriField) -> bool) {
        let removed: BTreeSet<String> = self
            .raw_main
            .iter()
            .filter(|(_, (field, _))| predicate(*field))
            .map(|(key, _)| key.clone())
            .collect();
        self.raw_main.retain(|key, _| !removed.contains(key));
        self.raw_dirty_main.retain(|key| !removed.contains(key));
    }

    fn new(baseline: NiriConfig, values: NiriValues, error: Option<String>) -> Self {
        Self {
            baseline,
            values,
            error,
            raw_main: BTreeMap::new(),
            raw_dirty_main: BTreeSet::new(),
            raw_spawn: BTreeMap::new(),
            raw_dirty_spawn: BTreeSet::new(),
            raw_bind_actions: BTreeMap::new(),
            raw_dirty_bind_actions: BTreeSet::new(),
            raw_window_rules: BTreeMap::new(),
            raw_dirty_window_rules: BTreeSet::new(),
            raw_layer_rules: BTreeMap::new(),
            raw_dirty_layer_rules: BTreeSet::new(),
            raw_outputs: BTreeMap::new(),
            raw_dirty_outputs: BTreeSet::new(),
            raw_output_layouts: BTreeMap::new(),
            raw_dirty_output_layouts: BTreeSet::new(),
            raw_workspace_layouts: BTreeMap::new(),
            raw_dirty_workspace_layouts: BTreeSet::new(),
            raw_error: false,
        }
    }
}

#[derive(Debug, Clone)]
struct GreetdForm {
    baseline: GreetdConfig,
    values: GreetdValues,
    render_cache: TomlRenderCache,
    error: Option<String>,
    raw: BTreeMap<String, (GreetdField, String)>,
    raw_dirty: BTreeSet<String>,
    raw_error: bool,
}

#[derive(Debug, Clone)]
struct LogNotifyForm {
    baseline: LogNotifyConfig,
    values: LogNotifyValues,
    render_cache: TomlRenderCache,
    error: Option<String>,
}

#[derive(Debug, Clone)]
struct RegreetForm {
    baseline: RegreetConfig,
    values: RegreetValues,
    env_rows: Vec<(String, String)>,
    render_cache: TomlRenderCache,
    error: Option<String>,
    raw: BTreeMap<String, (RegreetField, String)>,
    raw_dirty: BTreeSet<String>,
    raw_error: bool,
}

#[derive(Debug, Clone)]
struct VeilaForm {
    baseline: VeilaConfig,
    values: VeilaValues,
    json: JsonValue,
    render_cache: TomlRenderCache,
    error: Option<String>,
    json_dirty: bool,
}

#[derive(Debug, Clone)]
struct StasisForm {
    baseline: Option<StasisConfig>,
    values: StasisValues,
    selected_profile: Option<String>,
    profile_name: String,
    error: Option<String>,
}

#[derive(Debug, Clone)]
struct RaffiForm {
    baseline: RaffiConfig,
    values: RaffiValues,
    addons: Vec<(String, bool)>,
    error: Option<String>,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaffiField {
    Theme,
    FontSize,
    FontFamily,
    WindowWidth,
    WindowHeight,
    Padding,
    Opacity,
    ShowPreview,
    CloseOnAction,
    Launch,
    RaiseRunning,
    MaxHistory,
    SortMode,
    UiType,
    DefaultScriptShell,
    NoIcons,
    Blur,
    Renderer,
    MainViewChips,
    ClipboardHistory,
    ShowTips,
    VimMode,
    ThemeColor(usize),
    PreviewFontSize,
    PreviewFontFamily,
    PreviewMonoFont,
    PreviewWidth,
    PreviewColor(usize),
    MainViewEntries,
    MainViewExclude,
    Fallbacks,
    TerminalClasses,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebSearchField {
    Name,
    Keyword,
    Url,
    Icon,
    CloseOnAction,
}

impl WebSearchField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::Name => "e.g. GitHub",
            Self::Keyword => "e.g. gh",
            Self::Url => "https://example.com/search?q={query}",
            Self::Icon => "icon name",
            Self::CloseOnAction => "true, false, or empty",
        }
    }
}

impl RaffiField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::FontSize => "e.g. 20",
            Self::FontFamily => "e.g. Inter",
            Self::WindowWidth => "e.g. 800",
            Self::WindowHeight => "e.g. 600",
            Self::Padding => "e.g. 20",
            Self::Opacity => "0.0 to 1.0, e.g. 0.95",
            Self::MaxHistory => "e.g. 10",
            _ => "",
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StasisField {
    EnableLoginctlIntegration,
    EnableDbusInhibit,
    PreSuspendCommand,
    PrepareSleepCommand,
    MonitorGamepad,
    MonitorGames,
    PauseOnLidClose,
    MonitorMedia,
    IgnoreRemoteMedia,
    DebounceSeconds,
    LidCloseAction,
    LidOpenAction,
    NotifyOnUnpause,
    NotifyBeforeAction,
    NotificationIcon,
    LowPowerWhenIdle,
    LowPowerTimeout,
}

impl StasisField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::PreSuspendCommand | Self::PrepareSleepCommand => "shell command; empty disables",
            Self::DebounceSeconds => "e.g. 5 (seconds)",
            Self::LidCloseAction | Self::LidOpenAction => "shell command; empty disables",
            Self::NotificationIcon => "e.g. dialog-warning or path",
            Self::LowPowerTimeout => "e.g. 10 (seconds)",
            _ => "",
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StasisListKind {
    GameBlacklist,
    ExtraGames,
    MediaBlacklist,
    InhibitApps,
    SuspendInhibitApps,
    SuspendInhibitMedia,
}

impl StasisListKind {
    fn label_key(self) -> &'static str {
        match self {
            Self::GameBlacklist => "stasis-game-blacklist",
            Self::ExtraGames => "stasis-extra-games",
            Self::MediaBlacklist => "stasis-media-blacklist",
            Self::InhibitApps => "stasis-inhibit-apps",
            Self::SuspendInhibitApps => "stasis-suspend-inhibit-apps",
            Self::SuspendInhibitMedia => "stasis-suspend-inhibit-media",
        }
    }

    fn items(self, defaults: &StasisDefaults) -> Option<&Vec<StasisPattern>> {
        match self {
            Self::GameBlacklist => defaults.game_blacklist.as_ref(),
            Self::ExtraGames => defaults.extra_games.as_ref(),
            Self::MediaBlacklist => defaults.media_blacklist.as_ref(),
            Self::InhibitApps => defaults.inhibit_apps.as_ref(),
            Self::SuspendInhibitApps => defaults.suspend_inhibit_apps.as_ref(),
            Self::SuspendInhibitMedia => defaults.suspend_inhibit_media.as_ref(),
        }
    }

    fn items_mut(self, defaults: &mut StasisDefaults) -> &mut Option<Vec<StasisPattern>> {
        match self {
            Self::GameBlacklist => &mut defaults.game_blacklist,
            Self::ExtraGames => &mut defaults.extra_games,
            Self::MediaBlacklist => &mut defaults.media_blacklist,
            Self::InhibitApps => &mut defaults.inhibit_apps,
            Self::SuspendInhibitApps => &mut defaults.suspend_inhibit_apps,
            Self::SuspendInhibitMedia => &mut defaults.suspend_inhibit_media,
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StasisActionScope {
    Default,
    Ac,
    Battery,
}

impl StasisActionScope {
    fn heading_key(self) -> &'static str {
        match self {
            Self::Default => "stasis-actions-default",
            Self::Ac => "stasis-actions-ac",
            Self::Battery => "stasis-actions-battery",
        }
    }

    fn actions(self, defaults: &StasisDefaults) -> Option<&[StasisAction]> {
        match self {
            Self::Default => Some(&defaults.actions),
            Self::Ac => defaults.ac.as_deref(),
            Self::Battery => defaults.battery.as_deref(),
        }
    }

    fn actions_mut(self, defaults: &mut StasisDefaults) -> Option<&mut Vec<StasisAction>> {
        match self {
            Self::Default => Some(&mut defaults.actions),
            Self::Ac => defaults.ac.as_mut(),
            Self::Battery => defaults.battery.as_mut(),
        }
    }

    fn actions_mut_or_insert(self, defaults: &mut StasisDefaults) -> &mut Vec<StasisAction> {
        match self {
            Self::Default => &mut defaults.actions,
            Self::Ac => defaults.ac.get_or_insert_with(Vec::new),
            Self::Battery => defaults.battery.get_or_insert_with(Vec::new),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StasisTarget {
    Default,
    Profile,
}

impl StasisTarget {
    fn text(self, field: StasisField, value: String) -> Message {
        match self {
            Self::Default => Message::StasisText(field, value),
            Self::Profile => Message::StasisProfileText(field, value),
        }
    }

    fn boolean(self, field: StasisField, value: bool) -> Message {
        match self {
            Self::Default => Message::StasisBool(field, value),
            Self::Profile => Message::StasisProfileBool(field, value),
        }
    }

    fn list_add(self, kind: StasisListKind) -> Message {
        match self {
            Self::Default => Message::StasisListAdd(kind),
            Self::Profile => Message::StasisProfileListAdd(kind),
        }
    }

    fn list_delete(self, kind: StasisListKind, index: usize) -> Message {
        match self {
            Self::Default => Message::StasisListDelete(kind, index),
            Self::Profile => Message::StasisProfileListDelete(kind, index),
        }
    }

    fn list_text(self, kind: StasisListKind, index: usize, value: String) -> Message {
        match self {
            Self::Default => Message::StasisListText(kind, index, value),
            Self::Profile => Message::StasisProfileListText(kind, index, value),
        }
    }

    fn action_add(self, scope: StasisActionScope) -> Message {
        match self {
            Self::Default => Message::StasisActionAdd(scope),
            Self::Profile => Message::StasisProfileActionAdd(scope),
        }
    }

    fn action_delete(self, scope: StasisActionScope, index: usize) -> Message {
        match self {
            Self::Default => Message::StasisActionDelete(scope, index),
            Self::Profile => Message::StasisProfileActionDelete(scope, index),
        }
    }

    fn action_text(
        self,
        scope: StasisActionScope,
        index: usize,
        field: StasisActionField,
        value: String,
    ) -> Message {
        match self {
            Self::Default => Message::StasisActionText(scope, index, field, value),
            Self::Profile => Message::StasisProfileActionText(scope, index, field, value),
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StasisActionField {
    Name,
    Timeout,
    Command,
    ResumeCommand,
    Notification,
    NotificationIcon,
    NotifySecondsBefore,
}

impl StasisActionField {
    fn label_key(self) -> &'static str {
        match self {
            Self::Name => "stasis-action-name",
            Self::Timeout => "stasis-action-timeout",
            Self::Command => "stasis-action-command",
            Self::ResumeCommand => "stasis-action-resume",
            Self::Notification => "stasis-action-notification",
            Self::NotificationIcon => "stasis-action-notification-icon",
            Self::NotifySecondsBefore => "stasis-action-notify-before",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Name => "startup, dpms, custom_name",
            Self::Timeout | Self::NotifySecondsBefore => "seconds",
            Self::Command | Self::ResumeCommand => "shell command",
            Self::Notification => "notification text",
            Self::NotificationIcon => "icon name or path",
        }
    }

    fn value(self, action: &StasisAction) -> String {
        match self {
            Self::Name => action.name.clone(),
            Self::Timeout => number_text(action.timeout),
            Self::Command => action.command.clone().unwrap_or_default(),
            Self::ResumeCommand => action.resume_command.clone().unwrap_or_default(),
            Self::Notification => action.notification.clone().unwrap_or_default(),
            Self::NotificationIcon => action.notification_icon.clone().unwrap_or_default(),
            Self::NotifySecondsBefore => number_text(action.notify_seconds_before),
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VeilaEditTarget {
    Path(&'static str),
    Row(&'static str, usize, &'static str),
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VeilaField {
    Theme,
    LockAcquireTimeout,
    LockAutoReload,
    LockAutoReloadDebounce,
    LockLogToFile,
    LockLogFilePath,
    LockAuthBackoffBase,
    LockAuthBackoffMax,
    LockHideCursor,
    LockAllowEmptyPassword,
    LockScreenOffSeconds,
    LockPowerOffSecondary,
    LockSuspendSeconds,
    LockSuspendOnlyOnBattery,
    LockSkipSuspendWhileMedia,
    LockAvatarPath,
    IdleEnabled,
    IdleLockAfterSeconds,
    IdleLockBeforeSleep,
    BatteryEnabled,
    BatteryRefreshSeconds,
    FingerprintEnabled,
    FingerprintMaxFailed,
    WeatherEnabled,
    WeatherLocation,
    WeatherLatitude,
    WeatherLongitude,
    WeatherRefreshMinutes,
    WeatherUnit,
    PathText(&'static str),
    PathU8(&'static str),
    PathU16(&'static str),
    PathU64(&'static str),
    PathI16(&'static str),
    PathBool(&'static str),
    PathChoice(&'static str),
    RowText(&'static str, usize, &'static str),
    RowU8(&'static str, usize, &'static str),
    RowU16(&'static str, usize, &'static str),
    RowI16(&'static str, usize, &'static str),
    RowBool(&'static str, usize, &'static str),
    RowChoice(&'static str, usize, &'static str),
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VeilaListKind {
    BackgroundOutputs,
    SlideshowFiles,
    LayeredBlobs,
    NowPlayingInclude,
    NowPlayingExclude,
    VisualsBackdrop,
    VisualsLayer,
}

impl VeilaListKind {
    fn path(self) -> &'static str {
        match self {
            Self::BackgroundOutputs => "background.outputs",
            Self::SlideshowFiles => "background.slideshow.files",
            Self::LayeredBlobs => "background.layered.blobs",
            Self::NowPlayingInclude => "now_playing.include_players",
            Self::NowPlayingExclude => "now_playing.exclude_players",
            Self::VisualsBackdrop => "visuals.backdrop",
            Self::VisualsLayer => "visuals.layer",
        }
    }

    fn default_item(self) -> JsonValue {
        match self {
            Self::BackgroundOutputs => serde_json::json!({"name": "", "path": ""}),
            Self::SlideshowFiles | Self::NowPlayingInclude | Self::NowPlayingExclude => {
                JsonValue::String(String::new())
            }
            Self::LayeredBlobs => serde_json::json!({
                "color": "#ffffff",
                "opacity": 18,
                "x": 50,
                "y": 50,
                "size": 36
            }),
            Self::VisualsBackdrop => serde_json::json!({
                "enabled": true,
                "show_when": "always",
                "mode": "blur"
            }),
            Self::VisualsLayer => {
                serde_json::json!({"enabled": true, "kind": "text"})
            }
        }
    }
}

impl VeilaField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::Theme => "e.g. normandy",
            Self::LockAcquireTimeout => "e.g. 5 (seconds)",
            Self::LockAutoReloadDebounce => "e.g. 250 (milliseconds)",
            Self::LockLogFilePath => "e.g. ~/.local/state/veila/veila.log",
            Self::LockAuthBackoffBase => "e.g. 500 (milliseconds)",
            Self::LockAuthBackoffMax => "e.g. 30 (seconds)",
            Self::LockScreenOffSeconds => "seconds; empty disables",
            Self::LockSuspendSeconds => "seconds; empty disables",
            Self::LockAvatarPath => "image path; empty uses the system avatar",
            Self::IdleLockAfterSeconds => "e.g. 300 (5 to 86400)",
            Self::BatteryRefreshSeconds => "e.g. 30",
            Self::FingerprintMaxFailed => "e.g. 3",
            Self::WeatherLocation => "e.g. Rome,IT",
            Self::WeatherLatitude => "e.g. 4189 (degrees x100)",
            Self::WeatherLongitude => "e.g. 1250 (degrees x100)",
            Self::WeatherRefreshMinutes => "e.g. 30",
            _ => "",
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegreetField {
    SkipSelection,
    BackgroundPath,
    BackgroundFit,
    GtkDarkTheme,
    GtkCursorTheme,
    GtkCursorBlink,
    GtkFont,
    GtkIconTheme,
    GtkTheme,
    Greeting,
    ClockFormat,
    ClockResolution,
    ClockTimezone,
    ClockLabelWidth,
    ClockLocale,
    ClockJustification,
    ClockValign,
    ClockHalign,
    Reboot,
    Poweroff,
    X11Prefix,
}

impl RegreetField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::BackgroundPath => "e.g. /usr/share/backgrounds/greeter.jpg",
            Self::GtkCursorTheme => "e.g. Adwaita",
            Self::GtkFont => "e.g. Cantarell 16",
            Self::GtkIconTheme => "e.g. Adwaita",
            Self::GtkTheme => "e.g. Adwaita",
            Self::Greeting => "e.g. Welcome back!",
            Self::ClockFormat => "e.g. %a %H:%M",
            Self::ClockResolution => "e.g. 500ms",
            Self::ClockTimezone => "e.g. Europe/Rome (empty uses the system zone)",
            Self::ClockLabelWidth => "e.g. 150",
            Self::ClockLocale => "e.g. en_US (empty uses the system locale)",
            Self::Reboot => "space-separated, e.g. systemctl reboot",
            Self::Poweroff => "space-separated, e.g. systemctl poweroff",
            Self::X11Prefix => "space-separated, e.g. startx /usr/bin/env",
            _ => "",
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GreetdField {
    TerminalVt,
    TerminalSwitch,
    GeneralSourceProfile,
    GeneralRunfile,
    GeneralService,
    DefaultCommand,
    DefaultUser,
    DefaultService,
    InitialCommand,
    InitialUser,
    InitialService,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogNotifyField {
    GeneralLineCap,
    GeneralDroppedLog,
    GeneralDroppedLogMaxBytes,
    GeneralDroppedLogBackups,
    SourcePath(usize),
    SourcePattern(usize),
    SourceSummary(usize),
    SourceBody(usize),
    SourceCooldown(usize),
    SourceQueueCapacity(usize),
    SourceUrgency(usize),
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriEnvField {
    Name,
    Value,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriRecentBindField {
    Key,
    Action,
    Scope,
    Filter,
    TitleMode,
    Title,
}

impl NiriRecentBindField {
    fn options(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Action => Some(&["next-window", "previous-window"]),
            Self::Scope => Some(&["default", "all", "output", "workspace"]),
            Self::Filter => Some(&["all", "app-id"]),
            Self::TitleMode => Some(&["default", "null", "custom"]),
            _ => None,
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Key => "Mod+Tab",
            Self::Title => "optional hotkey overlay title",
            _ => "",
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriOutputField {
    Name,
    Mode,
    ModeCustom,
    Scale,
    X,
    Y,
    Transform,
    VariableRefreshRate,
    Off,
    FocusAtStartup,
    BackgroundColor,
    BackdropColor,
    HotCorners,
    Modeline,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriAnimationKind {
    WorkspaceSwitch,
    HorizontalViewMovement,
    WindowMovement,
    WindowOpen,
    WindowClose,
    WindowResize,
    ConfigNotification,
    ExitConfirmation,
    ScreenshotUi,
    OverviewOpenClose,
    RecentWindowsClose,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriAnimationField {
    Off,
    DurationMs,
    Curve,
    DampingRatio,
    Stiffness,
    Epsilon,
    CustomShader,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriField {
    LayoutGaps,
    BorderWidth,
    FocusRingWidth,
    StrutLeft,
    StrutRight,
    StrutTop,
    StrutBottom,
    LayoutBorderOff,
    LayoutBorderOn,
    LayoutBorderActiveColor,
    LayoutBorderInactiveColor,
    LayoutBorderUrgentColor,
    LayoutBorderActiveGradient,
    LayoutBorderInactiveGradient,
    LayoutBorderUrgentGradient,
    LayoutFocusRingOff,
    LayoutFocusRingOn,
    LayoutFocusRingActiveColor,
    LayoutFocusRingInactiveColor,
    LayoutFocusRingUrgentColor,
    LayoutFocusRingActiveGradient,
    LayoutFocusRingInactiveGradient,
    LayoutFocusRingUrgentGradient,
    LayoutShadowOff,
    LayoutShadowOn,
    LayoutShadowOffsetX,
    LayoutShadowOffsetY,
    LayoutShadowSoftness,
    LayoutShadowSpread,
    LayoutShadowDrawBehind,
    LayoutShadowColor,
    LayoutShadowInactiveColor,
    LayoutTabIndicatorOff,
    LayoutTabIndicatorOn,
    LayoutTabIndicatorHideSingle,
    LayoutTabIndicatorPlaceWithinColumn,
    LayoutTabIndicatorGap,
    LayoutTabIndicatorWidth,
    LayoutTabIndicatorLength,
    LayoutTabIndicatorPosition,
    LayoutTabIndicatorGapsBetween,
    LayoutTabIndicatorCornerRadius,
    LayoutTabIndicatorActiveColor,
    LayoutTabIndicatorInactiveColor,
    LayoutTabIndicatorUrgentColor,
    LayoutTabIndicatorActiveGradient,
    LayoutTabIndicatorInactiveGradient,
    LayoutTabIndicatorUrgentGradient,
    LayoutInsertHintOff,
    LayoutInsertHintOn,
    LayoutInsertHintColor,
    LayoutInsertHintGradient,
    LayoutPresetColumnWidths,
    LayoutDefaultColumnWidth,
    LayoutPresetWindowHeights,
    LayoutCenterFocusedColumn,
    LayoutAlwaysCenterSingleColumn,
    LayoutEmptyWorkspaceAboveFirst,
    LayoutDefaultColumnDisplay,
    LayoutBackgroundColor,
    AnimationsOff,
    AnimationsOn,
    AnimationsSlowdown,
    WindowOpenOff,
    WindowOpenMs,
    WindowOpenCurve,
    WindowOpenSpringDampingRatio,
    WindowOpenSpringStiffness,
    WindowOpenSpringEpsilon,
    WindowOpenCustomShader,
    WindowCloseOff,
    WindowCloseMs,
    WindowCloseCurve,
    WindowCloseSpringDampingRatio,
    WindowCloseSpringStiffness,
    WindowCloseSpringEpsilon,
    WindowCloseCustomShader,
    Animation(NiriAnimationKind, NiriAnimationField),
    KeyboardLayout,
    KeyboardXkbRules,
    KeyboardXkbModel,
    KeyboardXkbVariant,
    KeyboardXkbOptions,
    KeyboardXkbFile,
    KeyboardRepeatDelay,
    KeyboardRepeatRate,
    KeyboardTrackLayout,
    KeyboardNumlock,
    TouchpadTap,
    TouchpadNaturalScroll,
    TouchpadDwt,
    TouchpadOff,
    TouchpadDrag,
    TouchpadDragLock,
    TouchpadDwtp,
    TouchpadClickMethod,
    TouchpadScrollMethod,
    TouchpadScrollButton,
    TouchpadScrollButtonLock,
    TouchpadTapButtonMap,
    TouchpadLeftHanded,
    TouchpadDisabledOnExternalMouse,
    TouchpadMiddleEmulation,
    TouchpadScrollFactor,
    TouchpadAccelSpeed,
    TouchpadAccelProfile,
    MouseAccelSpeed,
    MouseAccelProfile,
    MouseNaturalScroll,
    MouseOff,
    MouseScrollMethod,
    MouseScrollButton,
    MouseScrollButtonLock,
    MouseLeftHanded,
    MouseMiddleEmulation,
    MouseScrollFactor,
    FocusFollowsMouse,
    FocusFollowsMouseMaxScroll,
    WarpMouseToFocus,
    WarpMouseToFocusMode,
    CursorSize,
    CursorTheme,
    CursorHideWhenTyping,
    CursorHideAfterInactiveMs,
    ScreenshotPath,
    HotkeySkip,
    HotkeyHideNotBound,
    XwaylandOn,
    OverviewShadowOn,
    OverviewShadowOffsetX,
    OverviewShadowOffsetY,
    SwitchLidOpen,
    SwitchLidClose,
    SwitchTabletModeOn,
    SwitchTabletModeOff,
    RecentWindowsOff,
    RecentWindowsOn,
    RecentWindowsDebounceMs,
    RecentWindowsOpenDelayMs,
    RecentWindowsHighlightActiveColor,
    RecentWindowsHighlightUrgentColor,
    RecentWindowsHighlightPadding,
    RecentWindowsHighlightCornerRadius,
    RecentWindowsPreviewsMaxHeight,
    RecentWindowsPreviewsMaxScale,
    HotCorners,
    HotCornersOff,
    HotCornerTopLeft,
    HotCornerTopRight,
    HotCornerBottomLeft,
    HotCornerBottomRight,
    EdgeViewWidth,
    EdgeViewHeight,
    EdgeViewDelay,
    EdgeViewSpeed,
    EdgeWorkspaceWidth,
    EdgeWorkspaceHeight,
    EdgeWorkspaceDelay,
    EdgeWorkspaceSpeed,
    ClipboardDisablePrimary,
    OverviewZoom,
    XwaylandOff,
    XwaylandPath,
    InputDisablePowerKey,
    InputWorkspaceBackAndForth,
    InputModKey,
    InputModKeyNested,
    OverviewBackdropColor,
    OverviewShadowOff,
    OverviewShadowSoftness,
    OverviewShadowSpread,
    OverviewShadowColor,
    TrackpointOff,
    TrackpointNaturalScroll,
    TrackpointAccelSpeed,
    TrackpointAccelProfile,
    TrackpointScrollMethod,
    TrackpointScrollButton,
    TrackpointScrollButtonLock,
    TrackpointLeftHanded,
    TrackpointMiddleEmulation,
    TrackballOff,
    TrackballNaturalScroll,
    TrackballAccelSpeed,
    TrackballAccelProfile,
    TrackballScrollMethod,
    TrackballScrollButton,
    TrackballScrollButtonLock,
    TrackballLeftHanded,
    TrackballMiddleEmulation,
    TabletOff,
    TabletMapOutput,
    TabletLeftHanded,
    TabletCalibration,
    TouchOff,
    TouchMapOutput,
    TouchCalibration,
}

impl NiriField {
    fn options(self) -> Option<&'static [&'static str]> {
        match self {
            Self::KeyboardTrackLayout => Some(&["global", "window"]),
            Self::TouchpadAccelProfile | Self::MouseAccelProfile => Some(&["adaptive", "flat"]),
            Self::LayoutCenterFocusedColumn => Some(&["never", "always", "on-overflow"]),
            Self::LayoutDefaultColumnDisplay => Some(&["normal", "tabbed"]),
            Self::LayoutTabIndicatorPosition => Some(&["left", "right", "top", "bottom"]),
            Self::TouchpadClickMethod => Some(&["button-areas", "clickfinger"]),
            Self::TouchpadScrollMethod | Self::MouseScrollMethod => {
                Some(&["no-scroll", "two-finger", "edge", "on-button-down"])
            }
            Self::TouchpadTapButtonMap => Some(&["left-right-middle", "left-middle-right"]),
            Self::WarpMouseToFocusMode => Some(&["center-xy", "center-xy-always"]),
            _ => None,
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::LayoutGaps => "pixels, e.g. 16",
            Self::BorderWidth | Self::FocusRingWidth => "pixels, e.g. 4",
            Self::StrutLeft | Self::StrutRight | Self::StrutTop | Self::StrutBottom => {
                "pixels, e.g. 0"
            }
            Self::AnimationsSlowdown => "factor, e.g. 1.0",
            Self::WindowOpenMs | Self::WindowCloseMs => "milliseconds, e.g. 150",
            Self::KeyboardLayout => "e.g. us,it",
            Self::KeyboardRepeatDelay => "milliseconds, e.g. 300",
            Self::KeyboardRepeatRate => "per second, e.g. 40",
            Self::TouchpadAccelSpeed | Self::MouseAccelSpeed => "-1.0..1.0, e.g. 0.2",
            Self::CursorSize => "pixels, e.g. 24",
            Self::CursorTheme => "e.g. Adwaita",
            Self::ScreenshotPath => "e.g. ~/Pictures/Screenshots/%Y-%m-%d.png",
            Self::HotCorners => "comma separated, e.g. top-left, top-right",
            Self::EdgeViewWidth
            | Self::EdgeViewHeight
            | Self::EdgeWorkspaceWidth
            | Self::EdgeWorkspaceHeight => "pixels, e.g. 30",
            Self::EdgeViewDelay | Self::EdgeWorkspaceDelay => "milliseconds, e.g. 100",
            Self::EdgeViewSpeed | Self::EdgeWorkspaceSpeed => "pixels/sec, e.g. 1500",
            Self::LayoutBorderActiveColor
            | Self::LayoutBorderInactiveColor
            | Self::LayoutBorderUrgentColor
            | Self::LayoutFocusRingActiveColor
            | Self::LayoutFocusRingInactiveColor
            | Self::LayoutFocusRingUrgentColor
            | Self::LayoutShadowColor
            | Self::LayoutShadowInactiveColor
            | Self::LayoutTabIndicatorActiveColor
            | Self::LayoutTabIndicatorInactiveColor
            | Self::LayoutTabIndicatorUrgentColor
            | Self::LayoutInsertHintColor
            | Self::LayoutBackgroundColor => "e.g. #7fc8ff",
            Self::LayoutShadowOffsetX
            | Self::LayoutShadowOffsetY
            | Self::OverviewShadowOffsetX
            | Self::OverviewShadowOffsetY => "pixels, e.g. 0",
            Self::LayoutShadowSoftness
            | Self::LayoutShadowSpread
            | Self::LayoutTabIndicatorGap
            | Self::LayoutTabIndicatorWidth
            | Self::LayoutTabIndicatorCornerRadius
            | Self::LayoutTabIndicatorGapsBetween
            | Self::OverviewShadowSoftness
            | Self::OverviewShadowSpread => "pixels, e.g. 5",
            Self::LayoutTabIndicatorLength => "0.0 to 1.0, e.g. 0.5",
            Self::LayoutPresetColumnWidths | Self::LayoutPresetWindowHeights => {
                "comma separated, e.g. proportion 0.5, fixed 1200"
            }
            Self::LayoutDefaultColumnWidth => "fixed:1200 or proportion:0.5",
            Self::KeyboardXkbRules | Self::KeyboardXkbModel | Self::KeyboardXkbVariant => {
                "e.g. evdev"
            }
            Self::KeyboardXkbOptions => "e.g. compose:ralt,ctrl:nocaps",
            Self::KeyboardXkbFile => "e.g. ~/.config/keymap.xkb",
            Self::TouchpadScrollButton | Self::MouseScrollButton => "button code, e.g. 273",
            Self::TouchpadScrollFactor | Self::MouseScrollFactor => "e.g. 1.0",
            Self::TabletMapOutput | Self::TouchMapOutput => "e.g. eDP-1",
            Self::TabletCalibration | Self::TouchCalibration => "6 comma separated numbers",
            Self::CursorHideAfterInactiveMs => "milliseconds, e.g. 1000",
            Self::SwitchLidOpen
            | Self::SwitchLidClose
            | Self::SwitchTabletModeOn
            | Self::SwitchTabletModeOff => "command and arguments",
            Self::RecentWindowsDebounceMs | Self::RecentWindowsOpenDelayMs => {
                "milliseconds, e.g. 750"
            }
            Self::RecentWindowsHighlightActiveColor | Self::RecentWindowsHighlightUrgentColor => {
                "e.g. #999999ff"
            }
            Self::RecentWindowsHighlightPadding | Self::RecentWindowsHighlightCornerRadius => {
                "pixels, e.g. 10"
            }
            Self::RecentWindowsPreviewsMaxHeight => "pixels, e.g. 480",
            Self::RecentWindowsPreviewsMaxScale => "0.0 to 1.0, e.g. 0.5",
            Self::LayoutBorderActiveGradient
            | Self::LayoutBorderInactiveGradient
            | Self::LayoutBorderUrgentGradient
            | Self::LayoutFocusRingActiveGradient
            | Self::LayoutFocusRingInactiveGradient
            | Self::LayoutFocusRingUrgentGradient
            | Self::LayoutTabIndicatorActiveGradient
            | Self::LayoutTabIndicatorInactiveGradient
            | Self::LayoutTabIndicatorUrgentGradient
            | Self::LayoutInsertHintGradient => {
                "from=\"#000000\" to=\"#ffffff\" angle=180 relative-to=\"window\" in=\"srgb\""
            }
            Self::WindowOpenCurve
            | Self::WindowCloseCurve
            | Self::Animation(_, NiriAnimationField::Curve) => {
                "linear, ease-out-quad, or cubic-bezier 0.1 0 0.9 1"
            }
            Self::WindowOpenCustomShader
            | Self::WindowCloseCustomShader
            | Self::Animation(_, NiriAnimationField::CustomShader) => "shader path or name",
            Self::WindowOpenSpringDampingRatio | Self::WindowCloseSpringDampingRatio => {
                "0.1 to 10.0, e.g. 1.0"
            }
            Self::WindowOpenSpringStiffness | Self::WindowCloseSpringStiffness => ">= 1, e.g. 1000",
            Self::WindowOpenSpringEpsilon | Self::WindowCloseSpringEpsilon => {
                "0.00001 to 0.1, e.g. 0.0001"
            }
            Self::Animation(_, NiriAnimationField::DurationMs) => "milliseconds, e.g. 150",
            Self::Animation(_, NiriAnimationField::DampingRatio) => "0.1 to 10.0, e.g. 1.0",
            Self::Animation(_, NiriAnimationField::Stiffness) => ">= 1, e.g. 1000",
            Self::Animation(_, NiriAnimationField::Epsilon) => "0.00001 to 0.1, e.g. 0.0001",
            _ => "",
        }
    }
}

impl NiriOutputField {
    fn options(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Transform => Some(&[
                "normal",
                "90",
                "180",
                "270",
                "flipped",
                "flipped-90",
                "flipped-180",
                "flipped-270",
            ]),
            Self::VariableRefreshRate => Some(&["always", "on-demand", "off"]),
            _ => None,
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Name => "e.g. eDP-1",
            Self::Mode => "e.g. 1920x1080@60",
            Self::ModeCustom => "custom mode requires WxH@refresh",
            Self::Scale => "e.g. 1.5",
            Self::X | Self::Y => "pixels, e.g. 0",
            Self::BackgroundColor | Self::BackdropColor => "e.g. #001100",
            Self::HotCorners => "comma separated corners, or off",
            Self::Modeline => {
                "clock hdisplay hsync_start hsync_end htotal vdisplay vsync_start vsync_end vtotal hsync vsync"
            }
            _ => "",
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriWorkspaceField {
    Name,
    OpenOnOutput,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriLayoutField {
    Gaps,
    BorderOff,
    BorderOn,
    BorderWidth,
    BorderActiveColor,
    BorderInactiveColor,
    BorderUrgentColor,
    BorderActiveGradient,
    BorderInactiveGradient,
    BorderUrgentGradient,
    FocusRingOff,
    FocusRingOn,
    FocusRingWidth,
    FocusRingActiveColor,
    FocusRingInactiveColor,
    FocusRingUrgentColor,
    FocusRingActiveGradient,
    FocusRingInactiveGradient,
    FocusRingUrgentGradient,
    ShadowOff,
    ShadowOn,
    ShadowOffsetX,
    ShadowOffsetY,
    ShadowSoftness,
    ShadowSpread,
    ShadowDrawBehind,
    ShadowColor,
    ShadowInactiveColor,
    TabIndicatorOff,
    TabIndicatorOn,
    TabIndicatorHideSingle,
    TabIndicatorPlaceWithinColumn,
    TabIndicatorGap,
    TabIndicatorWidth,
    TabIndicatorLength,
    TabIndicatorPosition,
    TabIndicatorGapsBetween,
    TabIndicatorCornerRadius,
    TabIndicatorActiveColor,
    TabIndicatorInactiveColor,
    TabIndicatorUrgentColor,
    TabIndicatorActiveGradient,
    TabIndicatorInactiveGradient,
    TabIndicatorUrgentGradient,
    InsertHintOff,
    InsertHintOn,
    InsertHintColor,
    InsertHintGradient,
    PresetColumnWidths,
    DefaultColumnWidth,
    PresetWindowHeights,
    CenterFocusedColumn,
    AlwaysCenterSingleColumn,
    EmptyWorkspaceAboveFirst,
    DefaultColumnDisplay,
    BackgroundColor,
    StrutLeft,
    StrutRight,
    StrutTop,
    StrutBottom,
}

impl NiriLayoutField {
    /// All layout-part fields in display order.
    #[must_use]
    pub fn all() -> &'static [Self] {
        &[
            Self::Gaps,
            Self::BorderOff,
            Self::BorderOn,
            Self::BorderWidth,
            Self::BorderActiveColor,
            Self::BorderInactiveColor,
            Self::BorderUrgentColor,
            Self::BorderActiveGradient,
            Self::BorderInactiveGradient,
            Self::BorderUrgentGradient,
            Self::FocusRingOff,
            Self::FocusRingOn,
            Self::FocusRingWidth,
            Self::FocusRingActiveColor,
            Self::FocusRingInactiveColor,
            Self::FocusRingUrgentColor,
            Self::FocusRingActiveGradient,
            Self::FocusRingInactiveGradient,
            Self::FocusRingUrgentGradient,
            Self::ShadowOff,
            Self::ShadowOn,
            Self::ShadowOffsetX,
            Self::ShadowOffsetY,
            Self::ShadowSoftness,
            Self::ShadowSpread,
            Self::ShadowDrawBehind,
            Self::ShadowColor,
            Self::ShadowInactiveColor,
            Self::TabIndicatorOff,
            Self::TabIndicatorOn,
            Self::TabIndicatorHideSingle,
            Self::TabIndicatorPlaceWithinColumn,
            Self::TabIndicatorGap,
            Self::TabIndicatorWidth,
            Self::TabIndicatorLength,
            Self::TabIndicatorPosition,
            Self::TabIndicatorGapsBetween,
            Self::TabIndicatorCornerRadius,
            Self::TabIndicatorActiveColor,
            Self::TabIndicatorInactiveColor,
            Self::TabIndicatorUrgentColor,
            Self::TabIndicatorActiveGradient,
            Self::TabIndicatorInactiveGradient,
            Self::TabIndicatorUrgentGradient,
            Self::InsertHintOff,
            Self::InsertHintOn,
            Self::InsertHintColor,
            Self::InsertHintGradient,
            Self::PresetColumnWidths,
            Self::DefaultColumnWidth,
            Self::PresetWindowHeights,
            Self::CenterFocusedColumn,
            Self::AlwaysCenterSingleColumn,
            Self::EmptyWorkspaceAboveFirst,
            Self::DefaultColumnDisplay,
            Self::BackgroundColor,
            Self::StrutLeft,
            Self::StrutRight,
            Self::StrutTop,
            Self::StrutBottom,
        ]
    }

    #[must_use]
    pub fn path(self) -> &'static str {
        match self {
            Self::Gaps => "gaps",
            Self::BorderOff => "border.off",
            Self::BorderOn => "border.on",
            Self::BorderWidth => "border.width",
            Self::BorderActiveColor => "border.active-color",
            Self::BorderInactiveColor => "border.inactive-color",
            Self::BorderUrgentColor => "border.urgent-color",
            Self::BorderActiveGradient => "border.active-gradient",
            Self::BorderInactiveGradient => "border.inactive-gradient",
            Self::BorderUrgentGradient => "border.urgent-gradient",
            Self::FocusRingOff => "focus-ring.off",
            Self::FocusRingOn => "focus-ring.on",
            Self::FocusRingWidth => "focus-ring.width",
            Self::FocusRingActiveColor => "focus-ring.active-color",
            Self::FocusRingInactiveColor => "focus-ring.inactive-color",
            Self::FocusRingUrgentColor => "focus-ring.urgent-color",
            Self::FocusRingActiveGradient => "focus-ring.active-gradient",
            Self::FocusRingInactiveGradient => "focus-ring.inactive-gradient",
            Self::FocusRingUrgentGradient => "focus-ring.urgent-gradient",
            Self::ShadowOff => "shadow.off",
            Self::ShadowOn => "shadow.on",
            Self::ShadowOffsetX => "shadow.offset.x",
            Self::ShadowOffsetY => "shadow.offset.y",
            Self::ShadowSoftness => "shadow.softness",
            Self::ShadowSpread => "shadow.spread",
            Self::ShadowDrawBehind => "shadow.draw-behind-window",
            Self::ShadowColor => "shadow.color",
            Self::ShadowInactiveColor => "shadow.inactive-color",
            Self::TabIndicatorOff => "tab-indicator.off",
            Self::TabIndicatorOn => "tab-indicator.on",
            Self::TabIndicatorHideSingle => "tab-indicator.hide-when-single-tab",
            Self::TabIndicatorPlaceWithinColumn => "tab-indicator.place-within-column",
            Self::TabIndicatorGap => "tab-indicator.gap",
            Self::TabIndicatorWidth => "tab-indicator.width",
            Self::TabIndicatorLength => "tab-indicator.length.total-proportion",
            Self::TabIndicatorPosition => "tab-indicator.position",
            Self::TabIndicatorGapsBetween => "tab-indicator.gaps-between-tabs",
            Self::TabIndicatorCornerRadius => "tab-indicator.corner-radius",
            Self::TabIndicatorActiveColor => "tab-indicator.active-color",
            Self::TabIndicatorInactiveColor => "tab-indicator.inactive-color",
            Self::TabIndicatorUrgentColor => "tab-indicator.urgent-color",
            Self::TabIndicatorActiveGradient => "tab-indicator.active-gradient",
            Self::TabIndicatorInactiveGradient => "tab-indicator.inactive-gradient",
            Self::TabIndicatorUrgentGradient => "tab-indicator.urgent-gradient",
            Self::InsertHintOff => "insert-hint.off",
            Self::InsertHintOn => "insert-hint.on",
            Self::InsertHintColor => "insert-hint.color",
            Self::InsertHintGradient => "insert-hint.gradient",
            Self::PresetColumnWidths => "preset-column-widths",
            Self::DefaultColumnWidth => "default-column-width",
            Self::PresetWindowHeights => "preset-window-heights",
            Self::CenterFocusedColumn => "center-focused-column",
            Self::AlwaysCenterSingleColumn => "always-center-single-column",
            Self::EmptyWorkspaceAboveFirst => "empty-workspace-above-first",
            Self::DefaultColumnDisplay => "default-column-display",
            Self::BackgroundColor => "background-color",
            Self::StrutLeft => "struts.left",
            Self::StrutRight => "struts.right",
            Self::StrutTop => "struts.top",
            Self::StrutBottom => "struts.bottom",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Gaps => "niri-gaps",
            Self::BorderOff => "niri-layout-border-off",
            Self::BorderOn => "niri-layout-border-on",
            Self::BorderWidth => "niri-border-width",
            Self::BorderActiveColor => "niri-layout-border-active-color",
            Self::BorderInactiveColor => "niri-layout-border-inactive-color",
            Self::BorderUrgentColor => "niri-layout-border-urgent-color",
            Self::BorderActiveGradient => "niri-layout-border-active-gradient",
            Self::BorderInactiveGradient => "niri-layout-border-inactive-gradient",
            Self::BorderUrgentGradient => "niri-layout-border-urgent-gradient",
            Self::FocusRingOff => "niri-layout-focus-ring-off",
            Self::FocusRingOn => "niri-layout-focus-ring-on",
            Self::FocusRingWidth => "niri-focus-ring-width",
            Self::FocusRingActiveColor => "niri-layout-focus-ring-active-color",
            Self::FocusRingInactiveColor => "niri-layout-focus-ring-inactive-color",
            Self::FocusRingUrgentColor => "niri-layout-focus-ring-urgent-color",
            Self::FocusRingActiveGradient => "niri-layout-focus-ring-active-gradient",
            Self::FocusRingInactiveGradient => "niri-layout-focus-ring-inactive-gradient",
            Self::FocusRingUrgentGradient => "niri-layout-focus-ring-urgent-gradient",
            Self::ShadowOff => "niri-layout-shadow-off",
            Self::ShadowOn => "niri-layout-shadow-on",
            Self::ShadowOffsetX => "niri-layout-shadow-offset-x",
            Self::ShadowOffsetY => "niri-layout-shadow-offset-y",
            Self::ShadowSoftness => "niri-layout-shadow-softness",
            Self::ShadowSpread => "niri-layout-shadow-spread",
            Self::ShadowDrawBehind => "niri-layout-shadow-draw-behind",
            Self::ShadowColor => "niri-layout-shadow-color",
            Self::ShadowInactiveColor => "niri-layout-shadow-inactive-color",
            Self::TabIndicatorOff => "niri-layout-tab-off",
            Self::TabIndicatorOn => "niri-layout-tab-on",
            Self::TabIndicatorHideSingle => "niri-layout-tab-hide-single",
            Self::TabIndicatorPlaceWithinColumn => "niri-layout-tab-place-within-column",
            Self::TabIndicatorGap => "niri-layout-tab-gap",
            Self::TabIndicatorWidth => "niri-layout-tab-width",
            Self::TabIndicatorLength => "niri-layout-tab-length",
            Self::TabIndicatorPosition => "niri-layout-tab-position",
            Self::TabIndicatorGapsBetween => "niri-layout-tab-gaps-between",
            Self::TabIndicatorCornerRadius => "niri-layout-tab-corner-radius",
            Self::TabIndicatorActiveColor => "niri-layout-tab-active-color",
            Self::TabIndicatorInactiveColor => "niri-layout-tab-inactive-color",
            Self::TabIndicatorUrgentColor => "niri-layout-tab-urgent-color",
            Self::TabIndicatorActiveGradient => "niri-layout-tab-active-gradient",
            Self::TabIndicatorInactiveGradient => "niri-layout-tab-inactive-gradient",
            Self::TabIndicatorUrgentGradient => "niri-layout-tab-urgent-gradient",
            Self::InsertHintOff => "niri-layout-insert-hint-off",
            Self::InsertHintOn => "niri-layout-insert-hint-on",
            Self::InsertHintColor => "niri-layout-insert-hint-color",
            Self::InsertHintGradient => "niri-layout-insert-hint-gradient",
            Self::PresetColumnWidths => "niri-layout-preset-column-widths",
            Self::DefaultColumnWidth => "niri-layout-default-column-width",
            Self::PresetWindowHeights => "niri-layout-preset-window-heights",
            Self::CenterFocusedColumn => "niri-layout-center-focused-column",
            Self::AlwaysCenterSingleColumn => "niri-layout-always-center-single-column",
            Self::EmptyWorkspaceAboveFirst => "niri-layout-empty-workspace-above-first",
            Self::DefaultColumnDisplay => "niri-layout-default-column-display",
            Self::BackgroundColor => "niri-layout-background-color",
            Self::StrutLeft => "niri-strut-left",
            Self::StrutRight => "niri-strut-right",
            Self::StrutTop => "niri-strut-top",
            Self::StrutBottom => "niri-strut-bottom",
        }
    }

    #[must_use]
    pub fn placeholder(self) -> &'static str {
        match self {
            Self::BorderActiveColor
            | Self::BorderInactiveColor
            | Self::BorderUrgentColor
            | Self::FocusRingActiveColor
            | Self::FocusRingInactiveColor
            | Self::FocusRingUrgentColor
            | Self::ShadowColor
            | Self::ShadowInactiveColor
            | Self::TabIndicatorActiveColor
            | Self::TabIndicatorInactiveColor
            | Self::TabIndicatorUrgentColor
            | Self::InsertHintColor
            | Self::BackgroundColor => "#rrggbb",
            Self::BorderActiveGradient
            | Self::BorderInactiveGradient
            | Self::BorderUrgentGradient
            | Self::FocusRingActiveGradient
            | Self::FocusRingInactiveGradient
            | Self::FocusRingUrgentGradient
            | Self::TabIndicatorActiveGradient
            | Self::TabIndicatorInactiveGradient
            | Self::TabIndicatorUrgentGradient
            | Self::InsertHintGradient => "from=\"#000000\" to=\"#ffffff\" angle=90",
            Self::PresetColumnWidths | Self::PresetWindowHeights => {
                "comma separated, e.g. proportion 0.5, fixed 1200"
            }
            Self::DefaultColumnWidth => "fixed:1200 or proportion:0.5",
            Self::CenterFocusedColumn => "never, always or on-overflow",
            Self::DefaultColumnDisplay => "normal or tabbed",
            Self::TabIndicatorPosition => "left or right",
            Self::StrutLeft | Self::StrutRight | Self::StrutTop | Self::StrutBottom => {
                "logical pixels, e.g. 0"
            }
            _ => "number",
        }
    }

    #[must_use]
    pub fn is_bool(self) -> bool {
        matches!(
            self,
            Self::BorderOff
                | Self::BorderOn
                | Self::FocusRingOff
                | Self::FocusRingOn
                | Self::ShadowOff
                | Self::ShadowOn
                | Self::ShadowDrawBehind
                | Self::TabIndicatorOff
                | Self::TabIndicatorOn
                | Self::TabIndicatorHideSingle
                | Self::TabIndicatorPlaceWithinColumn
                | Self::InsertHintOff
                | Self::InsertHintOn
                | Self::AlwaysCenterSingleColumn
                | Self::EmptyWorkspaceAboveFirst
        )
    }

    #[must_use]
    pub fn workspace_forbidden(self) -> bool {
        NiriLayoutPart::is_workspace_forbidden_path(self.path())
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriRuleMatchField {
    AppId,
    Title,
    Namespace,
    IsActive,
    IsFocused,
    IsActiveInColumn,
    IsFloating,
    IsWindowCastTarget,
    IsUrgent,
    AtStartup,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriWindowRuleField {
    AppId,
    Title,
    OpenOnOutput,
    OpenOnWorkspace,
    OpenMaximized,
    OpenMaximizedToEdges,
    OpenFullscreen,
    OpenFloating,
    OpenFocused,
    MinWidth,
    MinHeight,
    MaxWidth,
    MaxHeight,
    BorderWidth,
    BorderActiveColor,
    BorderInactiveColor,
    BorderUrgentColor,
    BorderActiveGradient,
    BorderInactiveGradient,
    BorderUrgentGradient,
    FocusRingWidth,
    FocusRingActiveColor,
    FocusRingInactiveColor,
    FocusRingUrgentColor,
    FocusRingActiveGradient,
    FocusRingInactiveGradient,
    FocusRingUrgentGradient,
    TabIndicatorActiveColor,
    TabIndicatorInactiveColor,
    TabIndicatorUrgentColor,
    TabIndicatorActiveGradient,
    TabIndicatorInactiveGradient,
    TabIndicatorUrgentGradient,
    DrawBorderWithBackground,
    DefaultColumnWidth,
    DefaultWindowHeight,
    DefaultColumnDisplay,
    FloatingX,
    FloatingY,
    FloatingRelativeTo,
    GeometryCornerRadius,
    ClipToGeometry,
    BabaIsFloat,
    BlockOutFrom,
    VariableRefreshRate,
    ScrollFactor,
    TiledState,
    RuleOpacity,
    ShadowOff,
    ShadowOffsetX,
    ShadowOffsetY,
    ShadowSoftness,
    ShadowSpread,
    ShadowColor,
    IsActive,
    IsFocused,
    IsActiveInColumn,
    IsFloating,
    IsWindowCastTarget,
    IsUrgent,
    MatchAtStartup,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiriLayerRuleField {
    Namespace,
    Opacity,
    BlockOutFrom,
    Radius,
    PlaceWithinBackdrop,
    BabaIsFloat,
    ShadowOff,
    ShadowOffsetX,
    ShadowOffsetY,
    ShadowSoftness,
    ShadowSpread,
    ShadowColor,
    AtStartup,
}

impl NiriLayerRuleField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::Namespace => "e.g. notifications",
            Self::Opacity => "0.0 to 1.0",
            Self::BlockOutFrom => "e.g. screen-capture",
            Self::Radius => "e.g. 12",
            Self::ShadowOffsetX | Self::ShadowOffsetY => "pixels, e.g. 0",
            Self::ShadowSoftness | Self::ShadowSpread => "e.g. 10",
            Self::ShadowColor => "e.g. #000000",
            _ => "",
        }
    }
}

impl NiriWindowRuleField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::AppId => "e.g. firefox",
            Self::Title => "e.g. Gmail",
            Self::OpenOnOutput => "e.g. eDP-1",
            Self::OpenOnWorkspace => "e.g. web",
            Self::MinWidth | Self::MinHeight | Self::MaxWidth | Self::MaxHeight => "e.g. 800",
            Self::BorderWidth | Self::FocusRingWidth => "e.g. 2",
            Self::BorderActiveColor
            | Self::BorderInactiveColor
            | Self::BorderUrgentColor
            | Self::FocusRingActiveColor
            | Self::FocusRingInactiveColor
            | Self::FocusRingUrgentColor => "e.g. #ff0000",
            Self::BorderActiveGradient
            | Self::BorderInactiveGradient
            | Self::BorderUrgentGradient
            | Self::FocusRingActiveGradient
            | Self::FocusRingInactiveGradient
            | Self::FocusRingUrgentGradient
            | Self::TabIndicatorActiveGradient
            | Self::TabIndicatorInactiveGradient
            | Self::TabIndicatorUrgentGradient => {
                "from=\"#000000\" to=\"#ffffff\" angle=180 relative-to=\"window\" in=\"srgb\""
            }
            Self::TabIndicatorActiveColor
            | Self::TabIndicatorInactiveColor
            | Self::TabIndicatorUrgentColor => "e.g. #ff0000",
            Self::DefaultColumnWidth | Self::DefaultWindowHeight => "fixed:1200 or proportion:0.75",
            Self::DefaultColumnDisplay => "normal or tabbed",
            Self::FloatingX | Self::FloatingY => "pixels, e.g. 100",
            Self::FloatingRelativeTo => "e.g. top-left",
            Self::GeometryCornerRadius => "e.g. 12",
            Self::BlockOutFrom => "e.g. screen-capture",
            Self::RuleOpacity => "0.0 to 1.0",
            Self::ScrollFactor => "e.g. 1.0",
            Self::ShadowOffsetX | Self::ShadowOffsetY => "pixels, e.g. 0",
            Self::ShadowSoftness | Self::ShadowSpread => "e.g. 10",
            Self::ShadowColor => "e.g. #000000",
            Self::ShadowOff => "",
            _ => "",
        }
    }
}

impl NiriRuleMatchField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::AppId => "e.g. firefox",
            Self::Title => "e.g. Gmail",
            Self::Namespace => "e.g. notifications",
            _ => "",
        }
    }
}

impl NiriWorkspaceField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::Name => "e.g. web",
            Self::OpenOnOutput => "e.g. eDP-1 (optional)",
        }
    }
}

impl NiriEnvField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::Name => "e.g. QT_QPA_PLATFORM",
            Self::Value => "e.g. wayland",
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomModuleField {
    Name,
    Command,
    Icon,
    Icons,
    ListenCommand,
    Alert,
    Kind,
    RightClick,
    MiddleClick,
    ScrollUp,
    ScrollDown,
}

impl CustomModuleField {
    fn options(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Kind => Some(&["Button", "Text"]),
            _ => None,
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Name => "e.g. appLauncher",
            Self::Command => "e.g. walker",
            Self::Icon => "e.g. A",
            Self::Icons => "regex=icon, e.g. ^spotify=S, ^firefox=F",
            Self::ListenCommand => "e.g. walker --listen",
            Self::Alert => "regex, e.g. ^urgent",
            Self::RightClick => "command for right click",
            Self::MiddleClick => "command for middle click",
            Self::ScrollUp => "command for scroll up",
            Self::ScrollDown => "command for scroll down",
            _ => "",
        }
    }
}

impl ButtonField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::Name => "e.g. Lock screen",
            Self::Icon => "e.g. lock",
            Self::Command => "e.g. loginctl lock-session",
            Self::StatusCommand => "optional status command",
            Self::Tooltip => "e.g. Lock the session",
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonField {
    Name,
    Icon,
    Command,
    StatusCommand,
    Tooltip,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AshellField {
    Language,
    Region,
    Position,
    Layer,
    Outputs,
    EscKey,
    AnimationsEnabled,
    LoggingLevel,
    LoggingTarget,
    LoggingDirectory,
    OsdEnabled,
    OsdTimeout,
    OsdVolumePercentage,
    OsdBrightnessPercentage,
    UpdatesCheckCommand,
    UpdatesUpdateCommand,
    UpdatesInterval,
    WorkspacesVisibility,
    WorkspacesIndicator,
    WorkspacesGroupByMonitor,
    WorkspacesFilling,
    WorkspacesSpecial,
    WorkspacesMax,
    WorkspacesNames,
    WorkspacesVirtual,
    WorkspacesInvertScroll,
    WindowTitleMode,
    WindowTitleTruncate,
    KeyboardLayoutLabels,
    SystemIndicators,
    SystemInterval,
    SystemCpuWarn,
    SystemCpuAlert,
    SystemCpuFormat,
    SystemMemoryWarn,
    SystemMemoryAlert,
    SystemMemoryFormat,
    SystemTemperatureWarn,
    SystemTemperatureAlert,
    SystemTemperatureSensor,
    SystemTemperatureUnits,
    SystemDiskWarn,
    SystemDiskAlert,
    SystemDiskFormat,
    SystemDiskMounts,
    NotificationsFormat,
    NotificationsShowTimestamps,
    NotificationsShowBodies,
    NotificationsGrouped,
    NotificationsToast,
    NotificationsToastPosition,
    NotificationsToastTimeout,
    NotificationsToastLimit,
    NotificationsToastMaxHeight,
    NotificationsHistoryLimit,
    NotificationsToastTimeoutBar,
    NotificationsBlocklist,
    TrayBlocklist,
    TrayRightClick,
    TempoClockFormat,
    TempoFormats,
    TempoTimezones,
    TempoWeatherLocation,
    TempoWeatherIndicator,
    TempoWindSpeedUnit,
    MediaIndicatorFormat,
    MediaIndicatorFields,
    MediaMaxTextLength,
    MediaVisualizer,
    MediaMenuVisualizer,
    MediaFramerate,
    MediaControlLeft,
    MediaControlMiddle,
    MediaControlRight,
    MediaControlScroll,
    SettingsLockCmd,
    SettingsShutdownCmd,
    SettingsSuspendCmd,
    SettingsHibernateCmd,
    SettingsRebootCmd,
    SettingsLogoutCmd,
    SettingsBatteryFormat,
    SettingsPeripheralBatteryFormat,
    SettingsAudioIndicatorFormat,
    SettingsMicrophoneIndicatorFormat,
    SettingsNetworkIndicatorFormat,
    SettingsNetworkBackend,
    SettingsBluetoothIndicatorFormat,
    SettingsBrightnessIndicatorFormat,
    SettingsAudioSinksMoreCmd,
    SettingsAudioSourcesMoreCmd,
    SettingsAudioSinkPostSwitchCmd,
    SettingsAudioSourcePostSwitchCmd,
    SettingsWifiMoreCmd,
    SettingsVpnMoreCmd,
    SettingsBluetoothMoreCmd,
    SettingsVolumeStep,
    SettingsMaxVolume,
    SettingsPeripheralIndicators,
    SettingsIndicators,
    SettingsBatteryHideWhenFull,
    SettingsPeripheralExpanded,
    SettingsBatteryHealth,
    SettingsRemoveAirplane,
    SettingsRemoveIdle,
    SettingsRemoveDnd,
    SettingsEnableTooltips,
    SettingsKeyboardBacklight,
    AppearanceFontName,
    AppearanceFontWeight,
    AppearanceScaleFactor,
    AppearanceOpacity,
    AppearanceBackgroundColor,
    AppearancePrimaryColor,
    AppearanceSuccessColor,
    AppearanceWarningColor,
    AppearanceDangerColor,
    AppearanceTextColor,
    AppearanceWorkspaceColors,
    AppearanceSpecialWorkspaceColors,
    AppearanceBlur,
    AppearanceModules,
    AppearanceBarSurface,
    AppearanceBarRadius,
    AppearanceBarMargin,
    AppearanceBarPadding,
    AppearanceBarBorderWidth,
    AppearanceBarBorderColor,
    AppearanceMenuBackdrop,
    ModulesLeft,
    ModulesCenter,
    ModulesRight,
}

impl AshellField {
    fn options(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Language | Self::Region => Some(&["en-US", "it-IT"]),
            Self::Position => Some(&["Top", "Bottom"]),
            Self::Layer => Some(&["Bottom", "Top", "Overlay"]),
            Self::LoggingLevel => Some(&["error", "warn", "info", "debug"]),
            Self::LoggingTarget => Some(&["file", "stdout", "stderr"]),
            Self::WorkspacesVisibility => {
                Some(&["All", "MonitorSpecific", "MonitorSpecificExclusive"])
            }
            Self::WorkspacesIndicator => Some(&["Name", "NameAndIcons"]),
            Self::WorkspacesInvertScroll => Some(&["All", "Mouse", "Trackpad"]),
            Self::WindowTitleMode => Some(&["Title", "Class", "InitialTitle", "InitialClass"]),
            Self::SystemCpuFormat => Some(&["Percentage", "Frequency"]),
            Self::SystemMemoryFormat => Some(&["Percentage", "Amount", "Fraction"]),
            Self::SystemTemperatureUnits => Some(&["Celsius", "Fahrenheit"]),
            Self::SystemDiskFormat => Some(&["Percentage", "Fraction"]),
            Self::NotificationsToastPosition => Some(&[
                "TopLeft",
                "TopRight",
                "TopCenter",
                "BottomLeft",
                "BottomRight",
                "BottomCenter",
            ]),
            Self::TrayRightClick => Some(&["Open", "Menu"]),
            Self::TempoWeatherIndicator => Some(&["IconAndTemperature", "Icon", "None"]),
            Self::TempoWindSpeedUnit => Some(&["Kmh", "Mph", "Ms"]),
            Self::MediaIndicatorFormat => Some(&["Icon", "Text", "IconAndText"]),
            Self::MediaVisualizer => Some(&["Background", "Before", "After"]),
            Self::MediaControlLeft | Self::MediaControlMiddle | Self::MediaControlRight => {
                Some(&["Menu", "Prev", "PlayPause", "Next", "None"])
            }
            Self::MediaControlScroll => Some(&["Volume", "None"]),
            Self::SettingsBatteryFormat
            | Self::SettingsPeripheralBatteryFormat
            | Self::SettingsAudioIndicatorFormat
            | Self::SettingsMicrophoneIndicatorFormat
            | Self::SettingsNetworkIndicatorFormat
            | Self::SettingsBluetoothIndicatorFormat
            | Self::SettingsBrightnessIndicatorFormat => Some(&[
                "Icon",
                "Percentage",
                "IconAndPercentage",
                "Time",
                "IconAndTime",
                "Name",
                "IconAndName",
                "PercentageAndTime",
                "IconAndPercentageAndTime",
            ]),
            Self::SettingsNetworkBackend => Some(&["auto", "disabled"]),
            Self::AppearanceFontWeight => Some(&[
                "thin",
                "extralight",
                "light",
                "normal",
                "medium",
                "semibold",
                "bold",
                "extrabold",
                "black",
            ]),
            Self::AppearanceBlur => Some(&["auto", "always", "never"]),
            Self::AppearanceBarSurface => Some(&["transparent", "solid"]),
            _ => None,
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Outputs => "e.g. [\"eDP-1\"] or \"All\"",
            Self::LoggingDirectory => "e.g. ~/.local/log",
            Self::OsdTimeout => "milliseconds, e.g. 1500",
            Self::UpdatesCheckCommand => "e.g. checkupdates",
            Self::UpdatesUpdateCommand => "e.g. paru -Syu",
            Self::UpdatesInterval => "seconds, e.g. 3600",
            Self::WorkspacesMax => "e.g. 10",
            Self::WorkspacesNames => "comma separated, e.g. 1, 2, 3",
            Self::WindowTitleTruncate => "characters, e.g. 150",
            Self::KeyboardLayoutLabels => "name=label, e.g. Italian=IT",
            Self::SystemIndicators => "e.g. [\"Cpu\", \"Memory\"]",
            Self::SystemInterval => "seconds, e.g. 5",
            Self::SystemCpuWarn
            | Self::SystemCpuAlert
            | Self::SystemMemoryWarn
            | Self::SystemMemoryAlert
            | Self::SystemDiskWarn
            | Self::SystemDiskAlert => "percent, e.g. 80",
            Self::SystemTemperatureWarn | Self::SystemTemperatureAlert => "degrees, e.g. 70",
            Self::SystemTemperatureSensor => "e.g. Cpu or acpitz temp1",
            Self::SystemDiskMounts => "comma separated, e.g. /, /home",
            Self::NotificationsFormat => "e.g. %H:%M",
            Self::NotificationsToastTimeout => "milliseconds, e.g. 5000",
            Self::NotificationsToastLimit => "e.g. 5",
            Self::NotificationsToastMaxHeight => "pixels, e.g. 150",
            Self::NotificationsHistoryLimit => "e.g. 200",
            Self::NotificationsBlocklist | Self::TrayBlocklist => "regex, comma separated",
            Self::TempoClockFormat => "e.g. %a %d %b %R",
            Self::TempoFormats => "comma separated, e.g. %H:%M, %Y-%m-%d %H:%M",
            Self::TempoTimezones => "comma separated, e.g. UTC, Europe/Rome",
            Self::TempoWeatherLocation => "e.g. { City = \"Rome\" }",
            Self::MediaIndicatorFields => "comma separated, e.g. Artist, Title",
            Self::MediaMaxTextLength => "characters, e.g. 100",
            Self::MediaFramerate => "frames/sec, e.g. 30",
            Self::SettingsLockCmd
            | Self::SettingsShutdownCmd
            | Self::SettingsSuspendCmd
            | Self::SettingsHibernateCmd
            | Self::SettingsRebootCmd
            | Self::SettingsLogoutCmd => "shell command, e.g. systemctl suspend",
            Self::SettingsAudioSinksMoreCmd
            | Self::SettingsAudioSourcesMoreCmd
            | Self::SettingsAudioSinkPostSwitchCmd
            | Self::SettingsAudioSourcePostSwitchCmd
            | Self::SettingsWifiMoreCmd
            | Self::SettingsVpnMoreCmd
            | Self::SettingsBluetoothMoreCmd => "command, e.g. pavucontrol",
            Self::SettingsVolumeStep => "1..50, e.g. 5",
            Self::SettingsMaxVolume => "1..200, e.g. 100",
            Self::SettingsPeripheralIndicators => "e.g. All or { Specific = [\"Keyboard\"] }",
            Self::SettingsIndicators => "e.g. [\"Audio\", \"Network\"]",
            Self::AppearanceFontName => "e.g. Noto Sans",
            Self::AppearanceScaleFactor => "0.1..2.0, e.g. 1.0",
            Self::AppearanceOpacity => "0.0..1.0, e.g. 0.95",
            Self::AppearanceBackgroundColor
            | Self::AppearancePrimaryColor
            | Self::AppearanceSuccessColor
            | Self::AppearanceWarningColor
            | Self::AppearanceDangerColor
            | Self::AppearanceTextColor => "e.g. #7aa2f7",
            Self::AppearanceWorkspaceColors | Self::AppearanceSpecialWorkspaceColors => {
                "e.g. [\"#7aa2f7\", \"#9ece6a\"]"
            }
            Self::AppearanceModules => "named styles, e.g. { default = { radius = \"lg\" } }",
            Self::AppearanceBarRadius => "e.g. lg",
            Self::AppearanceBarMargin => "e.g. md",
            Self::AppearanceBarPadding => "e.g. xs",
            Self::AppearanceBarBorderWidth => "pixels, e.g. 1",
            Self::AppearanceBarBorderColor => "e.g. background.strong",
            Self::AppearanceMenuBackdrop => "0.0..1.0, e.g. 0.3",
            Self::ModulesLeft | Self::ModulesCenter | Self::ModulesRight => "e.g. [\"Workspaces\"]",
            _ => "",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ValidationState {
    pub component: Component,
    pub result: Result<ValidationReport, String>,
}

impl GreetdField {
    fn placeholder(self) -> &'static str {
        match self {
            Self::TerminalVt => "e.g. next, current, none, or 1",
            Self::GeneralRunfile => "e.g. /run/greetd.run",
            Self::GeneralService => "e.g. greetd",
            Self::DefaultCommand => "e.g. agreety --cmd /bin/sh",
            Self::DefaultUser => "e.g. greeter",
            Self::DefaultService => "e.g. greetd-greeter",
            Self::InitialCommand => "optional command",
            Self::InitialUser => "optional user",
            Self::InitialService => "optional service",
            _ => "",
        }
    }
}

#[derive(Debug, Clone, Default)]
struct EditorState {
    original: Vec<u8>,
    draft: Vec<u8>,
    dirty: bool,
    read_error: Option<String>,
    notice: Option<String>,
}

impl EditorState {
    fn new(original: Vec<u8>) -> Self {
        Self {
            draft: original.clone(),
            original,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum WindowKind {
    Main,
    About,
    Preferences,
    ModuleLayout,
    CustomModules,
    AshellButtons,
    NiriOutputs,
    NiriLists,
    NiriBinds,
    Validation,
    AwwwPicker,
    Confirm(ConfirmKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum ConfirmKind {
    Overwrite(Component),
    ResetDefaults(Component),
    DeleteCustomModule { index: usize, generation: u64 },
    ApplyTheming,
    ApplyAwwwSession,
    ApplySettings,
    DiscardAndQuit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Overview,
    Ashell,
    Niri,
    Greetd,
    Regreet,
    Veila,
    Stasis,
    Raffi,
    LogNotify,
    Awww,
    AwwwSession,
    Apps,
    Theming,
    Settings,
}

#[derive(Debug, Clone)]
pub enum Message {
    WindowOpened(window::Id),
    ChildOpened(window::Id, WindowKind),
    WindowClosed(window::Id),
    WindowCloseRequested(window::Id),
    HeaderDrag(window::Id),
    HeaderMinimize(window::Id),
    HeaderMaximize(window::Id),
    HeaderClose(window::Id),
    WindowFocused(window::Id),
    WindowResized(window::Id, Size),
    CheckWindowMaximized(window::Id),
    WindowMaximizedLoaded {
        window: window::Id,
        maximized: bool,
    },
    RefreshSystemAppearance,
    SystemAppearanceLoaded {
        generation: u64,
        appearance: Box<Gtk4Appearance>,
    },
    RefreshDetection,
    DetectionLoaded {
        generation: u64,
        detection: Box<Detection>,
    },
    ShowOverview,
    SelectComponent(Component),
    ValidateCurrent,
    Apply(Component),
    FlushPendingDrafts,
    ValidationFinished {
        id: u64,
        component: Component,
        draft: Vec<u8>,
        detection: Box<Detection>,
        purpose: ValidationPurpose,
        fingerprint: ValidationFingerprint,
        fingerprint_stable: bool,
        result: Result<ValidationReport, ValidationFailure>,
    },
    ApplyFinished {
        id: u64,
        component: Component,
        draft: Vec<u8>,
        report: ValidationReport,
        context: ApplyContext,
        result: ApplyJobResult,
    },
    AwwwRuntimeFinished {
        id: u64,
        component: Component,
        persisted: bool,
        result: Result<(), String>,
    },
    AppsApplyFinished {
        id: u64,
        notice: Option<String>,
        result: AppsApplyResult,
        values: Option<MimeappsValues>,
    },
    AppsLoaded {
        id: u64,
        result: Result<Box<AppsCache>, String>,
    },
    NiriVersionLoaded {
        generation: u64,
        version: Option<String>,
    },
    Reload(Component),
    ResetDefaults(Component),
    AshellText(AshellField, String),
    AshellBool(AshellField, bool),
    AshellOutputs(String),
    NiriText(NiriField, String),
    NiriBool(NiriField, bool),
    NiriClearSpring(NiriAnimationKind),
    GreetdText(GreetdField, String),
    GreetdBool(GreetdField, bool),
    LogNotifyText(LogNotifyField, String),
    LogNotifyEnabled(usize, bool),
    LogNotifyUrgency(usize, String),
    LogNotifySourceAdd,
    LogNotifySourceDelete(usize),
    LogNotifySourceMove(usize, i32),
    LogNotifyCopySystem,
    RegreetText(RegreetField, String),
    RegreetBool(RegreetField, bool),
    RegreetChoice(RegreetField, String),
    RegreetEnvAdd,
    RegreetEnvDelete(usize),
    RegreetEnvKey(usize, String),
    RegreetEnvValue(usize, String),
    VeilaText(VeilaField, String),
    VeilaBool(VeilaField, bool),
    VeilaChoice(VeilaField, String),
    VeilaListAdd(VeilaListKind),
    VeilaListDelete(VeilaListKind, usize),
    StasisText(StasisField, String),
    StasisBool(StasisField, bool),
    StasisListAdd(StasisListKind),
    StasisListDelete(StasisListKind, usize),
    StasisListText(StasisListKind, usize, String),
    StasisActionAdd(StasisActionScope),
    StasisActionDelete(StasisActionScope, usize),
    StasisActionText(StasisActionScope, usize, StasisActionField, String),
    StasisProfileAdd,
    StasisProfileDelete(String),
    StasisProfileSelect(String),
    StasisProfileName(String),
    StasisProfileRename,
    StasisProfileMode(String),
    StasisProfileText(StasisField, String),
    StasisProfileBool(StasisField, bool),
    StasisProfileListAdd(StasisListKind),
    StasisProfileListDelete(StasisListKind, usize),
    StasisProfileListText(StasisListKind, usize, String),
    StasisProfileActionAdd(StasisActionScope),
    StasisProfileActionDelete(StasisActionScope, usize),
    StasisProfileActionText(StasisActionScope, usize, StasisActionField, String),
    RaffiText(RaffiField, String),
    RaffiBool(RaffiField, bool),
    RaffiChoice(RaffiField, String),
    RaffiAddon(String, bool),
    AwwwPath(String),
    AwwwResize(ResizeMode),
    AwwwBrowse,
    AwwwEnter(PathBuf),
    AwwwPick(PathBuf),
    AwwwPickerEnter(window::Id, PathBuf),
    AwwwPickerPick(window::Id, PathBuf),
    AwwwPickerScanned {
        generation: u64,
        directory: Option<PathBuf>,
        entries: Vec<PathBuf>,
        dirs: BTreeSet<PathBuf>,
    },
    AwwwApply,
    AwwwRemove,
    AwwwSessionPath(String),
    AwwwSessionBrowse,
    AwwwSessionApply,
    AwwwSessionRuntimeFinished {
        id: u64,
        result: Result<(), String>,
    },
    OpenApps,
    OpenTheming,
    OpenSettings,
    SettingsBool(Feature, bool),
    SettingsReload,
    SettingsApply,
    SettingsApplyFinished {
        id: u64,
        result: Result<ApplyOutcome, String>,
    },
    ReloadTheming,
    ThemingDataLoaded {
        generation: u64,
        appearance_generation: u64,
        window_buttons_edit_generation: u64,
        reset_window_buttons: bool,
        preserve_error: bool,
        data: Box<ThemingData>,
    },
    ThemingWindowButton(WindowButton, bool),
    ApplyTheming,
    ThemingApplyFinished {
        id: u64,
        result: Result<ThemeApplyReport, String>,
    },
    AppsSearch(String),
    AppsPrevPage,
    AppsNextPage,
    AppsSetRole(usize, String),
    AppsResetRole(usize),
    AppsSetType(String, String),
    RaffiWebAdd,
    RaffiWebDelete(usize),
    RaffiWebText(usize, WebSearchField, String),
    AppsResetType(String),
    SetLanguage(String),
    OpenAbout,
    OpenPreferences,
    OpenModuleLayout,
    OpenCustomModules,
    OpenAshellButtons,
    ButtonAdd,
    ButtonDelete(usize),
    ButtonText(usize, ButtonField, String),
    OpenNiriOutputs,
    OpenNiriLists,
    OpenNiriBinds,
    OpenValidation,
    NiriBindAdd,
    NiriBindDelete(usize),
    NiriBindKey(usize, String),
    NiriBindActions(usize, String),
    NiriRecentBindAdd,
    NiriRecentBindDelete(usize),
    NiriRecentBindMove(usize, i32),
    NiriRecentBindText(usize, NiriRecentBindField, String),
    NiriRecentBindBool(usize, bool),
    NiriEnvAdd,
    NiriEnvDelete(usize),
    NiriEnvText(usize, NiriEnvField, String),
    NiriSpawnAdd,
    NiriSpawnDelete(usize),
    NiriSpawnText(usize, String),
    NiriOutputAdd,
    NiriOutputDelete(usize),
    NiriOutputText(usize, NiriOutputField, String),
    NiriOutputBool(usize, NiriOutputField, bool),
    NiriOutputLayoutText(usize, NiriLayoutField, String),
    NiriOutputLayoutBool(usize, NiriLayoutField, bool),
    NiriOutputLayoutClear(usize),
    NiriWorkspaceAdd,
    NiriWorkspaceDelete(usize),
    NiriWorkspaceText(usize, NiriWorkspaceField, String),
    NiriWorkspaceLayoutText(usize, NiriLayoutField, String),
    NiriWorkspaceLayoutBool(usize, NiriLayoutField, bool),
    NiriWorkspaceLayoutClear(usize),
    NiriWindowRuleAdd,
    NiriWindowRuleDelete(usize),
    NiriWindowRuleText(usize, NiriWindowRuleField, String),
    NiriWindowRuleBool(usize, NiriWindowRuleField, bool),
    NiriWindowRuleExcludeAdd(usize),
    NiriWindowRuleExcludeDelete(usize, usize),
    NiriWindowRuleExcludeText(usize, usize, NiriRuleMatchField, String),
    NiriWindowRuleExcludeBool(usize, usize, NiriRuleMatchField, bool),
    NiriLayerRuleAdd,
    NiriLayerRuleDelete(usize),
    NiriLayerRuleText(usize, NiriLayerRuleField, String),
    NiriLayerRuleBool(usize, NiriLayerRuleField, bool),
    NiriLayerRuleExcludeAdd(usize),
    NiriLayerRuleExcludeDelete(usize, usize),
    NiriLayerRuleExcludeText(usize, usize, NiriRuleMatchField, String),
    NiriLayerRuleExcludeBool(usize, usize, NiriRuleMatchField, bool),
    NiriDebugFlag(String, bool),
    NiriDebugText(String, String),
    CustomModuleAdd,
    CustomModuleText(usize, CustomModuleField, String),
    CustomModuleDelete(usize),
    CustomModuleMove(usize, i32),
    Confirm(window::Id),
    Cancel(window::Id),
    Quit,
}

/// Window-control action recognized from a keyboard shortcut.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowShortcut {
    Minimize,
    Maximize,
    Close,
}

/// Map a keyboard event to a window-control action, exposed for tests.
#[doc(hidden)]
#[must_use]
pub fn window_shortcut_for_event(event: &iced::keyboard::Event) -> Option<WindowShortcut> {
    let iced::keyboard::Event::KeyPressed {
        key,
        modifiers,
        repeat: false,
        ..
    } = event
    else {
        return None;
    };
    if *modifiers != iced::keyboard::Modifiers::ALT {
        return None;
    }
    let iced::keyboard::Key::Named(named) = key else {
        return None;
    };
    match named {
        iced::keyboard::key::Named::F4 => Some(WindowShortcut::Close),
        iced::keyboard::key::Named::F9 => Some(WindowShortcut::Minimize),
        iced::keyboard::key::Named::F10 => Some(WindowShortcut::Maximize),
        _ => None,
    }
}

fn window_shortcut_message(
    event: iced::Event,
    status: iced::event::Status,
    window: window::Id,
) -> Option<Message> {
    if !matches!(status, iced::event::Status::Ignored) {
        return None;
    }
    let iced::Event::Keyboard(event) = event else {
        return None;
    };
    window_shortcut_for_event(&event).map(|shortcut| match shortcut {
        WindowShortcut::Minimize => Message::HeaderMinimize(window),
        WindowShortcut::Maximize => Message::HeaderMaximize(window),
        WindowShortcut::Close => Message::HeaderClose(window),
    })
}

fn system_appearance_for_home(home: Option<&Path>) -> Gtk4Appearance {
    system_appearance_for_config_home(home, None)
}

fn appearance_config_root(
    home: Option<&Path>,
    config_home_override: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(config_home) = config_home_override {
        return Some(config_home.to_path_buf());
    }
    let home = home?;
    theming::ThemeRoots::from_env(home)
        .ok()
        .map(|roots| roots.config_home)
}

fn system_appearance_for_config_home(
    home: Option<&Path>,
    config_home_override: Option<&Path>,
) -> Gtk4Appearance {
    match appearance_config_root(home, config_home_override) {
        Some(config_home) => read_gtk4_appearance(&config_home),
        None => Gtk4Appearance::default(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AppearanceFileFingerprint {
    dev: u64,
    ino: u64,
    len: u64,
    mtime: i64,
    mtime_nsec: i64,
    ctime: i64,
    ctime_nsec: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct AppearanceFingerprint {
    settings: Option<AppearanceFileFingerprint>,
    css: Option<AppearanceFileFingerprint>,
}

fn appearance_file_fingerprint(path: &Path) -> Option<AppearanceFileFingerprint> {
    let metadata = std::fs::symlink_metadata(path).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some(AppearanceFileFingerprint {
            dev: metadata.dev(),
            ino: metadata.ino(),
            len: metadata.len(),
            mtime: metadata.mtime(),
            mtime_nsec: metadata.mtime_nsec(),
            ctime: metadata.ctime(),
            ctime_nsec: metadata.ctime_nsec(),
        })
    }
    #[cfg(not(unix))]
    {
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_nanos() as i64);
        Some(AppearanceFileFingerprint {
            dev: 0,
            ino: 0,
            len: metadata.len(),
            mtime: modified,
            mtime_nsec: 0,
            ctime: 0,
            ctime_nsec: 0,
        })
    }
}

fn appearance_fingerprint_for_config_home(
    home: Option<&Path>,
    config_home_override: Option<&Path>,
) -> AppearanceFingerprint {
    let Some(root) = appearance_config_root(home, config_home_override) else {
        return AppearanceFingerprint::default();
    };
    let gtk4 = root.join("gtk-4.0");
    AppearanceFingerprint {
        settings: appearance_file_fingerprint(&gtk4.join("settings.ini")),
        css: appearance_file_fingerprint(&gtk4.join("gtk.css")),
    }
}

fn theming_status_for(
    home: &Path,
    config: &Path,
    config_home_override: Option<&Path>,
) -> ThemingStatus {
    let Some(config_home) = config_home_override else {
        return theming::status_in(home, config);
    };
    match theming::ThemeRoots::resolve(home, Some(config_home), None, None) {
        Ok(roots) => theming::status_in_roots(&roots, config),
        Err(_) => ThemingStatus {
            available: false,
            source: None,
            targets: Vec::new(),
            show_minimize: true,
            show_maximize: true,
            show_close: true,
        },
    }
}

fn apply_theming_with_config_home(
    home: &Path,
    config: &Path,
    buttons: WindowButtons,
    config_home_override: Option<&Path>,
) -> Result<ThemeApplyReport, theming::ThemingError> {
    let Some(config_home) = config_home_override else {
        return theming::apply_in_buttons(home, config, buttons);
    };
    let roots = theming::ThemeRoots::resolve(home, Some(config_home), None, None)?;
    theming::apply_in_with_roots_buttons(&roots, config, buttons, &theming::system_exists)
}

fn compute_theming_data(
    home: Option<PathBuf>,
    config: Result<PathBuf, String>,
    fallback_window_buttons: WindowButtons,
    config_home_override: Option<PathBuf>,
) -> ThemingData {
    let appearance =
        system_appearance_for_config_home(home.as_deref(), config_home_override.as_deref());
    compute_theming_data_with_appearance(
        home,
        config,
        fallback_window_buttons,
        config_home_override.as_deref(),
        appearance,
    )
}

fn compute_theming_data_with_appearance(
    home: Option<PathBuf>,
    config: Result<PathBuf, String>,
    fallback_window_buttons: WindowButtons,
    config_home_override: Option<&Path>,
    appearance: Gtk4Appearance,
) -> ThemingData {
    let config = match config {
        Ok(path) => path,
        Err(error) => {
            return ThemingData {
                status: None,
                snapshot: None,
                error: Some(error),
                appearance,
            };
        }
    };
    let (snapshot, snapshot_error) = match theming::snapshot_in(&config) {
        Ok(snapshot) => (Some(snapshot), None),
        Err(theming::ThemingError::Unavailable(_)) => (None, None),
        Err(error) => (None, Some(error.to_string())),
    };
    let status = if let Some(home) = &home {
        theming_status_for(home, &config, config_home_override)
    } else {
        let available = config.is_file();
        ThemingStatus {
            available,
            source: available.then_some(theming::ThemeSource::Ashell),
            targets: Vec::new(),
            show_minimize: fallback_window_buttons.minimize,
            show_maximize: fallback_window_buttons.maximize,
            show_close: fallback_window_buttons.close,
        }
    };
    ThemingData {
        status: Some(status),
        snapshot,
        error: snapshot_error,
        appearance,
    }
}

fn wallpaper_picker_start_directory(raw_path: &str) -> PathBuf {
    Path::new(raw_path)
        .parent()
        .filter(|parent| parent.is_dir())
        .map(Path::to_path_buf)
        .or_else(|| env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn session_picker_start_directory(raw_path: &str, home: Option<PathBuf>) -> PathBuf {
    Path::new(raw_path)
        .parent()
        .filter(|parent| parent.is_dir())
        .map(Path::to_path_buf)
        .or_else(|| home.filter(|home| home.is_dir()))
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn scan_awww_directory(directory: PathBuf) -> Option<(PathBuf, Vec<PathBuf>, BTreeSet<PathBuf>)> {
    let directory = directory.canonicalize().unwrap_or(directory);
    let read_dir = std::fs::read_dir(&directory).ok()?;
    let mut collected: Vec<(bool, PathBuf)> = Vec::new();
    for entry in read_dir.take(AWWW_PICKER_SCAN_LIMIT).filter_map(Result::ok) {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let is_dir = file_type.is_dir();
        if is_dir || is_image_path(&path) {
            collected.push((is_dir, path));
        }
    }
    collected.sort_by(|(left_dir, left), (right_dir, right)| {
        right_dir
            .cmp(left_dir)
            .then_with(|| left.file_name().cmp(&right.file_name()))
    });
    collected.truncate(AWWW_PICKER_LIMIT);
    let dirs = collected
        .iter()
        .filter(|(is_dir, _)| *is_dir)
        .map(|(_, path)| path.clone())
        .collect();
    let entries = collected.into_iter().map(|(_, path)| path).collect();
    Some((directory, entries, dirs))
}

impl App {
    fn new(args: Args) -> (Self, Task<Message>) {
        let home = theming::user_home().ok();
        let system_appearance = system_appearance_for_home(home.as_deref());
        let resolved_theme = theme::theme_for_appearance(&system_appearance);
        let appearance_fingerprint = Some(appearance_fingerprint_for_config_home(
            home.as_deref(),
            None,
        ));
        let (id, open) = window::open(main_window_settings(&system_appearance));

        let mut windows = BTreeMap::new();
        windows.insert(id, WindowKind::Main);
        let window_maximized = BTreeMap::from([(id, false)]);
        let paths = ConfigPaths::resolve(&overrides(&args)).map(|mut paths| {
            if let Some(path) = &args.mimeapps_config {
                paths.mimeapps = path.clone();
            }
            paths
        });
        let preferences = paths
            .as_ref()
            .ok()
            .and_then(|paths| Preferences::load(&paths.preferences).ok())
            .unwrap_or_default();
        let locale = initial_locale(
            &args,
            paths.as_ref().ok().map(|paths| paths.preferences.as_path()),
        );
        let settings_path = settings_path_for(&args, &paths);
        let detection = Detection::detect_with_settings(&settings_path);
        let settings = initial_settings_state(&args, &detection, &settings_path);
        let mut app = Self {
            args,
            detection,
            section: Section::Overview,
            windows,
            main_window: Some(id),
            paths,
            settings,
            home,
            theming: ThemingState::default(),
            system_appearance,
            resolved_theme,
            appearance_fingerprint,
            appearance_generation: 0,
            appearance_refresh_generation: None,
            appearance_refresh_fingerprint: None,
            appearance_refresh_queued: false,
            appearance_apply_count: 0,
            appearance_config_home: None,
            window_maximized,
            main_window_width: MAIN_WINDOW_WIDTH,
            locale,
            translator: translator(locale),
            editors: BTreeMap::new(),
            ashell_form: None,
            niri_form: None,
            greetd_form: None,
            log_notify_form: None,
            regreet_form: None,
            veila_form: None,
            stasis_form: None,
            raffi_form: None,
            preferences,
            awww_resize_error: None,
            awww_path: String::new(),
            awww_pickers: BTreeMap::new(),
            awww_picker: None,
            awww_pending_pickers: VecDeque::new(),
            awww_scan_generation: 0,
            awww_notice: None,
            awww_error: None,
            pending_awww: None,
            overwrite_payloads: BTreeMap::new(),
            awww_session_path: String::new(),
            awww_session_notice: None,
            awww_session_error: None,
            awww_session_pending: None,
            awww_session_payloads: BTreeMap::new(),
            apps_write_pending: None,
            apps_load_pending: None,
            apps_cache: None,
            apps_cache_revision: 0,
            apps_load_revision: 0,
            apps_cache_loads: 0,
            apps_index_builds: 0,
            apps_mime_refreshes: 0,
            apps_roots: None,
            apps_search: String::new(),
            apps_page: 0,
            apps_notice: None,
            apps_error: None,
            apps_error_origin: None,
            niri_version: None,
            niri_version_generation: 0,
            niri_version_probe: None,
            niri_version_timeout: NIRI_VERSION_TIMEOUT,
            awww_timeout: wallpaper::AWWW_TIMEOUT,
            validation: None,
            validations: BTreeMap::new(),
            validation_cache: BTreeMap::new(),
            validation_dependency_reads: 0,
            pending_operations: BTreeMap::new(),
            next_operation_id: 0,
            operation_runtime: OperationRuntime::Iced,
            draft_render_pending: BTreeSet::new(),
            draft_edit_generation: 0,
            draft_render_count: BTreeMap::new(),
            form_cache_builds: BTreeMap::new(),
            custom_module_generation: 0,
            detection_generation: 0,
            theming_data_generation: 0,
            in_raw_commit: false,
            shutdown_refused: false,
        };
        let initial_appearance = app.system_appearance.clone();
        let theming_task = app.apply_initial_theming(initial_appearance);
        let version_task = app.request_niri_version();
        (
            app,
            Task::batch(vec![
                open.map(Message::WindowOpened),
                theming_task,
                version_task,
            ]),
        )
    }

    /// Build an `App` without opening a window. Test and CLI code use this.
    #[doc(hidden)]
    #[must_use]
    pub fn for_test(args: Args, detection: Detection) -> Self {
        Self::for_test_with_runtime(args, detection, OperationRuntime::TestInline)
    }

    /// Build a test `App` whose operations run only when driven by the test.
    #[doc(hidden)]
    #[must_use]
    pub fn for_test_deferred(args: Args, detection: Detection) -> Self {
        Self::for_test_with_runtime(
            args,
            detection,
            OperationRuntime::TestManual {
                jobs: VecDeque::new(),
            },
        )
    }

    /// Build a test `App` whose operations run on real worker threads.
    #[doc(hidden)]
    #[must_use]
    pub fn for_test_threaded(args: Args, detection: Detection) -> Self {
        Self::for_test_with_runtime(
            args,
            detection,
            OperationRuntime::TestThreaded {
                receivers: VecDeque::new(),
            },
        )
    }

    fn for_test_with_runtime(
        args: Args,
        detection: Detection,
        operation_runtime: OperationRuntime,
    ) -> Self {
        let paths =
            ConfigPaths::from_dirs(Some(Path::new("/nonexistent")), None, &overrides(&args)).map(
                |mut paths| {
                    if let Some(path) = &args.mimeapps_config {
                        paths.mimeapps = path.clone();
                    }
                    paths
                },
            );
        let locale = args
            .lang
            .as_deref()
            .and_then(Locale::from_tag)
            .unwrap_or(Locale::EnUs);
        let settings_path = settings_path_for(&args, &paths);
        let settings = initial_settings_state(&args, &detection, &settings_path);
        let main_window = window::Id::unique();
        let mut windows = BTreeMap::new();
        windows.insert(main_window, WindowKind::Main);
        let window_maximized = BTreeMap::from([(main_window, false)]);
        let system_appearance = Gtk4Appearance::default();
        let resolved_theme = theme::theme_for_appearance(&system_appearance);
        let mut app = Self {
            args,
            detection,
            section: Section::Overview,
            windows,
            main_window: Some(main_window),
            paths,
            settings,
            home: None,
            theming: ThemingState::default(),
            system_appearance,
            resolved_theme,
            appearance_fingerprint: None,
            appearance_generation: 0,
            appearance_refresh_generation: None,
            appearance_refresh_fingerprint: None,
            appearance_refresh_queued: false,
            appearance_apply_count: 0,
            appearance_config_home: None,
            window_maximized,
            main_window_width: MAIN_WINDOW_WIDTH,
            locale,
            translator: translator(locale),
            editors: BTreeMap::new(),
            ashell_form: None,
            niri_form: None,
            greetd_form: None,
            log_notify_form: None,
            regreet_form: None,
            veila_form: None,
            stasis_form: None,
            raffi_form: None,
            preferences: Preferences::default(),
            awww_resize_error: None,
            awww_path: String::new(),
            awww_pickers: BTreeMap::new(),
            awww_picker: None,
            awww_pending_pickers: VecDeque::new(),
            awww_scan_generation: 0,
            awww_notice: None,
            awww_error: None,
            pending_awww: None,
            overwrite_payloads: BTreeMap::new(),
            awww_session_path: String::new(),
            awww_session_notice: None,
            awww_session_error: None,
            awww_session_pending: None,
            awww_session_payloads: BTreeMap::new(),
            apps_write_pending: None,
            apps_load_pending: None,
            apps_cache: None,
            apps_cache_revision: 0,
            apps_load_revision: 0,
            apps_cache_loads: 0,
            apps_index_builds: 0,
            apps_mime_refreshes: 0,
            apps_roots: None,
            apps_search: String::new(),
            apps_page: 0,
            apps_notice: None,
            apps_error: None,
            apps_error_origin: None,
            niri_version: None,
            niri_version_generation: 0,
            niri_version_probe: None,
            niri_version_timeout: NIRI_VERSION_TIMEOUT,
            awww_timeout: wallpaper::AWWW_TIMEOUT,
            validation: None,
            validations: BTreeMap::new(),
            validation_cache: BTreeMap::new(),
            validation_dependency_reads: 0,
            pending_operations: BTreeMap::new(),
            next_operation_id: 0,
            operation_runtime,
            draft_render_pending: BTreeSet::new(),
            draft_edit_generation: 0,
            draft_render_count: BTreeMap::new(),
            form_cache_builds: BTreeMap::new(),
            custom_module_generation: 0,
            detection_generation: 0,
            theming_data_generation: 0,
            in_raw_commit: false,
            shutdown_refused: false,
        };
        let _ = app.refresh_theming_data();
        app
    }

    /// Apply one message. Exposed for tests and the app shell.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(id) => {
                self.windows.entry(id).or_insert(WindowKind::Main);
                self.window_maximized.entry(id).or_insert(false);
                Task::none()
            }
            Message::ChildOpened(id, kind) => {
                self.windows.insert(id, kind);
                self.window_maximized.insert(id, false);
                match kind {
                    WindowKind::AwwwPicker => self.register_picker_window(id),
                    WindowKind::Confirm(ConfirmKind::Overwrite(Component::Niri)) => {
                        let payload = self.pending_awww.take();
                        self.overwrite_payloads.insert(id, payload);
                    }
                    WindowKind::Confirm(ConfirmKind::ApplyAwwwSession) => {
                        if let Some(image) = self.awww_session_pending.take() {
                            self.awww_session_payloads.insert(id, image);
                        }
                    }
                    _ => {}
                }
                Task::none()
            }
            Message::WindowClosed(id) => {
                let removed = self.windows.remove(&id);
                self.window_maximized.remove(&id);
                self.overwrite_payloads.remove(&id);
                self.awww_session_payloads.remove(&id);
                if matches!(removed, Some(WindowKind::AwwwPicker)) {
                    self.awww_pickers.remove(&id);
                    if self.awww_picker == Some(id) {
                        self.awww_picker = self.awww_pickers.keys().next_back().copied();
                    }
                }
                if self.main_window == Some(id) {
                    self.main_window = None;
                    iced::exit()
                } else {
                    Task::none()
                }
            }
            Message::WindowCloseRequested(id) => self.request_window_close(id),
            Message::HeaderDrag(id) => window::drag(id),
            Message::HeaderMinimize(id) => window::minimize(id, true),
            Message::HeaderMaximize(id) => self.toggle_window_maximized(id),
            Message::HeaderClose(id) => self.request_window_close(id),
            Message::WindowFocused(id) => Task::batch([
                self.request_system_appearance_refresh(),
                self.check_window_maximized(id),
            ]),
            Message::WindowResized(id, size) => {
                if self.main_window == Some(id) {
                    self.main_window_width = size.width;
                }
                self.check_window_maximized(id)
            }
            Message::CheckWindowMaximized(id) => self.check_window_maximized(id),
            Message::WindowMaximizedLoaded { window, maximized } => {
                self.window_maximized.insert(window, maximized);
                Task::none()
            }
            Message::RefreshSystemAppearance => self.request_system_appearance_refresh(),
            Message::SystemAppearanceLoaded {
                generation,
                appearance,
            } => self.handle_system_appearance_loaded(generation, *appearance),
            Message::RefreshDetection => {
                self.detection_generation = self.detection_generation.wrapping_add(1);
                let generation = self.detection_generation;
                let path = self.settings.path.clone();
                let fallback_detection = self.detection.clone();
                let fallback = Message::DetectionLoaded {
                    generation,
                    detection: Box::new(fallback_detection),
                };
                self.spawn_job(
                    move || Message::DetectionLoaded {
                        generation,
                        detection: Box::new(Detection::detect_with_settings(&path)),
                    },
                    fallback,
                )
            }
            Message::DetectionLoaded {
                generation,
                detection,
            } => {
                if generation != self.detection_generation {
                    return Task::none();
                }
                self.replace_detection(*detection)
            }
            Message::ShowOverview => {
                self.section = Section::Overview;
                Task::none()
            }
            Message::SelectComponent(component) => {
                let mut task: Task<Message> = Task::none();
                if self.component_available(component) {
                    match component {
                        Component::Awww => self.open_awww(),
                        Component::AwwwSession => self.open_awww_session(),
                        _ => self.ensure_editor(component),
                    }
                    self.section = match component {
                        Component::Ashell => Section::Ashell,
                        Component::Niri => Section::Niri,
                        Component::Greetd => Section::Greetd,
                        Component::Regreet => Section::Regreet,
                        Component::Veila => Section::Veila,
                        Component::Stasis => Section::Stasis,
                        Component::Raffi => Section::Raffi,
                        Component::LogNotify => Section::LogNotify,
                        Component::Awww => Section::Awww,
                        Component::AwwwSession => Section::AwwwSession,
                    };
                    if component == Component::Ashell {
                        task = self.request_theming_refresh_for_selection();
                    }
                }
                task
            }
            Message::ValidateCurrent => self.validate_current(),
            Message::Apply(component) => self.apply_component(component, false),
            Message::FlushPendingDrafts => {
                self.flush_all_pending_drafts();
                Task::none()
            }
            Message::ValidationFinished {
                id,
                component,
                draft,
                detection,
                purpose,
                fingerprint,
                fingerprint_stable,
                result,
            } => self.handle_validation_finished(
                id,
                component,
                draft,
                *detection,
                purpose,
                ValidationCompletion {
                    result,
                    fingerprint,
                    fingerprint_stable,
                },
            ),
            Message::ApplyFinished {
                id,
                component,
                draft,
                report,
                context,
                result,
            } => self.handle_apply_finished(id, component, draft, report, context, result),
            Message::AwwwRuntimeFinished {
                id,
                component,
                persisted,
                result,
            } => self.handle_awww_runtime_finished(id, component, persisted, result),
            Message::AppsApplyFinished {
                id,
                notice,
                result,
                values,
            } => self.handle_apps_apply_finished(id, notice, result, values),
            Message::AppsLoaded { id, result } => self.handle_apps_loaded(id, result),
            Message::NiriVersionLoaded {
                generation,
                version,
            } => {
                if generation == self.niri_version_generation {
                    self.niri_version = version;
                    if self
                        .niri_version_probe
                        .as_ref()
                        .is_some_and(|(_, probe_generation)| *probe_generation == generation)
                    {
                        self.niri_version_probe = None;
                    }
                }
                Task::none()
            }
            Message::Reload(component) => {
                if self.is_pending_operation(component) {
                    return Task::none();
                }
                self.reload_component(component)
            }
            Message::OpenTheming => self.open_theming(),
            Message::OpenSettings => {
                self.section = Section::Settings;
                Task::none()
            }
            Message::SettingsBool(feature, enabled) => {
                if self.settings.pending.is_none() && self.settings.load_error.is_none() {
                    self.settings.draft.set(feature, enabled);
                    self.settings.notice = None;
                    self.settings.error = None;
                }
                Task::none()
            }
            Message::SettingsReload => self.reload_settings(),
            Message::SettingsApply => self.request_settings_apply(),
            Message::SettingsApplyFinished { id, result } => {
                self.handle_settings_apply_finished(id, result)
            }
            Message::ReloadTheming => {
                if self.theming.pending_apply.is_none() {
                    self.reload_theming()
                } else {
                    Task::none()
                }
            }
            Message::ThemingDataLoaded {
                generation,
                appearance_generation,
                window_buttons_edit_generation,
                reset_window_buttons,
                preserve_error,
                data,
            } => self.handle_theming_data_loaded(
                generation,
                appearance_generation,
                window_buttons_edit_generation,
                reset_window_buttons,
                preserve_error,
                *data,
            ),
            Message::ThemingWindowButton(button, value) => {
                if self.theming.pending_apply.is_none() {
                    let mut buttons = self.theming.window_buttons;
                    let slot = match button {
                        WindowButton::Minimize => &mut buttons.minimize,
                        WindowButton::Maximize => &mut buttons.maximize,
                        WindowButton::Close => &mut buttons.close,
                    };
                    if *slot != value {
                        *slot = value;
                        self.theming.window_buttons = buttons;
                        self.theming.window_buttons_edit_generation =
                            self.theming.window_buttons_edit_generation.wrapping_add(1);
                    }
                }
                Task::none()
            }
            Message::ApplyTheming => self.request_theming_apply(),
            Message::ThemingApplyFinished { id, result } => {
                self.handle_theming_apply_finished(id, result)
            }
            Message::ResetDefaults(component) => {
                if component == Component::Ashell && !self.is_pending_operation(component) {
                    self.open_confirm(ConfirmKind::ResetDefaults(component))
                } else {
                    Task::none()
                }
            }
            Message::AshellText(field, value) => {
                self.update_ashell_text(field, &value);
                Task::none()
            }
            Message::AshellBool(field, value) => {
                self.update_ashell_bool(field, value);
                Task::none()
            }
            Message::AshellOutputs(value) => {
                self.update_ashell_outputs(&value);
                Task::none()
            }
            Message::NiriText(field, value) => {
                self.update_niri_text(field, &value);
                Task::none()
            }
            Message::NiriBool(field, value) => {
                self.update_niri_bool(field, value);
                Task::none()
            }
            Message::NiriClearSpring(kind) => {
                self.clear_niri_spring(kind);
                Task::none()
            }
            Message::GreetdText(field, value) => {
                self.update_greetd_text(field, &value);
                Task::none()
            }
            Message::GreetdBool(field, value) => {
                self.update_greetd_bool(field, value);
                Task::none()
            }
            Message::LogNotifyText(field, value) => {
                self.update_log_notify_text(field, &value);
                Task::none()
            }
            Message::LogNotifyEnabled(index, value) => {
                self.update_log_notify_enabled(index, value);
                Task::none()
            }
            Message::LogNotifyUrgency(index, value) => {
                self.update_log_notify_urgency(index, &value);
                Task::none()
            }
            Message::LogNotifySourceAdd => {
                self.add_log_notify_source();
                Task::none()
            }
            Message::LogNotifySourceDelete(index) => {
                self.delete_log_notify_source(index);
                Task::none()
            }
            Message::LogNotifySourceMove(index, delta) => {
                self.move_log_notify_source(index, delta);
                Task::none()
            }
            Message::LogNotifyCopySystem => self.copy_log_notify_system_config(),
            Message::RegreetText(field, value) => {
                self.update_regreet_text(field, &value);
                Task::none()
            }
            Message::RegreetBool(field, value) => {
                self.update_regreet_bool(field, value);
                Task::none()
            }
            Message::RegreetChoice(field, value) => {
                self.update_regreet_text(field, &value);
                Task::none()
            }
            Message::RegreetEnvAdd => {
                self.regreet_env_add();
                Task::none()
            }
            Message::RegreetEnvDelete(index) => {
                self.regreet_env_delete(index);
                Task::none()
            }
            Message::RegreetEnvKey(index, value) => {
                self.update_regreet_env_row(index, true, &value);
                Task::none()
            }
            Message::RegreetEnvValue(index, value) => {
                self.update_regreet_env_row(index, false, &value);
                Task::none()
            }
            Message::VeilaText(field, value) => {
                self.update_veila_text(field, &value);
                Task::none()
            }
            Message::VeilaBool(field, value) => {
                self.update_veila_bool(field, value);
                Task::none()
            }
            Message::VeilaChoice(field, value) => {
                self.update_veila_text(field, &value);
                Task::none()
            }
            Message::VeilaListAdd(kind) => {
                self.veila_list_add(kind);
                Task::none()
            }
            Message::VeilaListDelete(kind, index) => {
                self.veila_list_delete(kind, index);
                Task::none()
            }
            Message::StasisText(field, value) => {
                self.update_stasis_text(field, &value);
                Task::none()
            }
            Message::StasisBool(field, value) => {
                self.update_stasis_bool(field, value);
                Task::none()
            }
            Message::StasisListAdd(kind) => {
                self.stasis_list_add(kind);
                Task::none()
            }
            Message::StasisListDelete(kind, index) => {
                self.stasis_list_delete(kind, index);
                Task::none()
            }
            Message::StasisListText(kind, index, value) => {
                self.update_stasis_list_text(kind, index, &value);
                Task::none()
            }
            Message::StasisActionAdd(scope) => {
                self.stasis_action_add(scope);
                Task::none()
            }
            Message::StasisActionDelete(scope, index) => {
                self.stasis_action_delete(scope, index);
                Task::none()
            }
            Message::StasisActionText(scope, index, field, value) => {
                self.update_stasis_action_text(scope, index, field, &value);
                Task::none()
            }
            Message::StasisProfileAdd => {
                self.stasis_profile_add();
                Task::none()
            }
            Message::StasisProfileDelete(name) => {
                self.stasis_profile_delete(&name);
                Task::none()
            }
            Message::StasisProfileSelect(name) => {
                self.stasis_profile_select(&name);
                Task::none()
            }
            Message::StasisProfileName(name) => {
                self.update_stasis_profile_name(&name);
                Task::none()
            }
            Message::StasisProfileRename => {
                self.stasis_profile_rename();
                Task::none()
            }
            Message::StasisProfileMode(mode) => {
                self.stasis_profile_mode(&mode);
                Task::none()
            }
            Message::StasisProfileText(field, value) => {
                self.update_stasis_profile_text(field, &value);
                Task::none()
            }
            Message::StasisProfileBool(field, value) => {
                self.update_stasis_profile_bool(field, value);
                Task::none()
            }
            Message::StasisProfileListAdd(kind) => {
                self.stasis_profile_list_add(kind);
                Task::none()
            }
            Message::StasisProfileListDelete(kind, index) => {
                self.stasis_profile_list_delete(kind, index);
                Task::none()
            }
            Message::StasisProfileListText(kind, index, value) => {
                self.update_stasis_profile_list_text(kind, index, &value);
                Task::none()
            }
            Message::StasisProfileActionAdd(scope) => {
                self.stasis_profile_action_add(scope);
                Task::none()
            }
            Message::StasisProfileActionDelete(scope, index) => {
                self.stasis_profile_action_delete(scope, index);
                Task::none()
            }
            Message::StasisProfileActionText(scope, index, field, value) => {
                self.update_stasis_profile_action_text(scope, index, field, &value);
                Task::none()
            }
            Message::RaffiText(field, value) => {
                self.update_raffi_text(field, &value);
                Task::none()
            }
            Message::RaffiBool(field, value) => {
                self.update_raffi_bool(field, value);
                Task::none()
            }
            Message::RaffiChoice(field, value) => {
                self.update_raffi_text(field, &value);
                Task::none()
            }
            Message::RaffiAddon(name, enabled) => self.toggle_raffi_addon(&name, enabled),
            Message::RaffiWebAdd => {
                self.raffi_web_add();
                Task::none()
            }
            Message::RaffiWebDelete(index) => {
                self.raffi_web_delete(index);
                Task::none()
            }
            Message::RaffiWebText(index, field, value) => {
                self.raffi_web_text(index, field, &value);
                Task::none()
            }
            Message::AwwwPath(value) => {
                self.awww_path = value;
                Task::none()
            }
            Message::AwwwResize(mode) => {
                self.set_awww_resize(mode);
                Task::none()
            }
            Message::AwwwBrowse => self.awww_open_picker(),
            Message::AwwwEnter(path) => self.awww_enter(path),
            Message::AwwwPick(path) => self.awww_pick(path),
            Message::AwwwPickerEnter(id, path) => self.awww_picker_enter(id, path),
            Message::AwwwPickerPick(id, path) => self.awww_picker_pick(id, path),
            Message::AwwwPickerScanned {
                generation,
                directory,
                entries,
                dirs,
            } => {
                self.handle_picker_scanned(generation, directory, entries, dirs);
                Task::none()
            }
            Message::AwwwApply => self.apply_awww(),
            Message::AwwwRemove => self.remove_awww(),
            Message::AwwwSessionPath(value) => {
                self.awww_session_path = value;
                Task::none()
            }
            Message::AwwwSessionBrowse => self.awww_session_open_picker(),
            Message::AwwwSessionApply => self.apply_awww_session(),
            Message::AwwwSessionRuntimeFinished { id, result } => {
                self.handle_awww_session_runtime_finished(id, result)
            }
            Message::OpenApps => {
                if self.apps_available() {
                    let task = self.open_apps();
                    self.section = Section::Apps;
                    return task;
                }
                Task::none()
            }
            Message::AppsSearch(value) => {
                self.apps_search = value;
                self.apps_page = 0;
                if let Some(cache) = &mut self.apps_cache {
                    cache.apply_search(&self.apps_search);
                }
                Task::none()
            }
            Message::AppsPrevPage => {
                self.apps_page = self.apps_page.saturating_sub(1);
                Task::none()
            }
            Message::AppsNextPage => {
                self.apps_page = self.apps_page.saturating_add(1);
                Task::none()
            }
            Message::AppsSetRole(index, desktop) => self.apps_set_role(index, &desktop),
            Message::AppsResetRole(index) => self.apps_reset_role(index),
            Message::AppsSetType(mime_type, desktop) => self.apps_set_type(&mime_type, &desktop),
            Message::AppsResetType(mime_type) => self.apps_reset_type(&mime_type),
            Message::SetLanguage(tag) => {
                self.set_language(&tag);
                Task::none()
            }
            Message::OpenAbout => self.open_child(WindowKind::About, (520.0, 420.0)),
            Message::OpenPreferences => self.open_child(WindowKind::Preferences, (420.0, 260.0)),
            Message::OpenModuleLayout => self.open_child(WindowKind::ModuleLayout, (620.0, 420.0)),
            Message::OpenCustomModules => {
                self.open_child(WindowKind::CustomModules, (720.0, 560.0))
            }
            Message::OpenNiriOutputs => self.open_child(WindowKind::NiriOutputs, (720.0, 560.0)),
            Message::OpenNiriLists => self.open_child(WindowKind::NiriLists, (720.0, 620.0)),
            Message::OpenNiriBinds => self.open_child(WindowKind::NiriBinds, (720.0, 620.0)),
            Message::OpenValidation => self.open_child(WindowKind::Validation, (620.0, 440.0)),
            Message::NiriBindAdd => {
                self.add_niri_bind();
                Task::none()
            }
            Message::NiriBindDelete(index) => {
                self.delete_niri_bind(index);
                Task::none()
            }
            Message::NiriBindKey(index, value) => {
                self.update_niri_bind_key(index, &value);
                Task::none()
            }
            Message::NiriBindActions(index, value) => {
                self.update_niri_bind_actions(index, &value);
                Task::none()
            }
            Message::NiriRecentBindAdd => {
                self.add_niri_recent_bind();
                Task::none()
            }
            Message::NiriRecentBindDelete(index) => {
                self.delete_niri_recent_bind(index);
                Task::none()
            }
            Message::NiriRecentBindMove(index, direction) => {
                self.move_niri_recent_bind(index, direction);
                Task::none()
            }
            Message::NiriRecentBindText(index, field, value) => {
                self.update_niri_recent_bind_text(index, field, &value);
                Task::none()
            }
            Message::NiriRecentBindBool(index, value) => {
                self.update_niri_recent_bind_bool(index, value);
                Task::none()
            }
            Message::NiriEnvAdd => {
                self.add_niri_env();
                Task::none()
            }
            Message::NiriEnvDelete(index) => {
                self.delete_niri_env(index);
                Task::none()
            }
            Message::NiriEnvText(index, field, value) => {
                self.update_niri_env(index, field, &value);
                Task::none()
            }
            Message::NiriSpawnAdd => {
                self.add_niri_spawn();
                Task::none()
            }
            Message::NiriSpawnDelete(index) => {
                self.delete_niri_spawn(index);
                Task::none()
            }
            Message::NiriSpawnText(index, value) => {
                self.update_niri_spawn(index, &value);
                Task::none()
            }
            Message::NiriOutputAdd => {
                self.add_niri_output();
                Task::none()
            }
            Message::NiriOutputDelete(index) => {
                self.delete_niri_output(index);
                Task::none()
            }
            Message::NiriOutputText(index, field, value) => {
                self.update_niri_output(index, field, &value);
                Task::none()
            }
            Message::NiriOutputBool(index, field, value) => {
                self.update_niri_output_bool(index, field, value);
                Task::none()
            }
            Message::NiriOutputLayoutText(index, field, value) => {
                self.update_niri_output_layout_text(index, field, &value);
                Task::none()
            }
            Message::NiriOutputLayoutBool(index, field, value) => {
                self.update_niri_output_layout_bool(index, field, value);
                Task::none()
            }
            Message::NiriOutputLayoutClear(index) => {
                self.clear_niri_output_layout(index);
                Task::none()
            }
            Message::NiriWorkspaceAdd => {
                self.add_niri_workspace();
                Task::none()
            }
            Message::NiriWorkspaceDelete(index) => {
                self.delete_niri_workspace(index);
                Task::none()
            }
            Message::NiriWorkspaceText(index, field, value) => {
                self.update_niri_workspace(index, field, &value);
                Task::none()
            }
            Message::NiriWorkspaceLayoutText(index, field, value) => {
                self.update_niri_workspace_layout_text(index, field, &value);
                Task::none()
            }
            Message::NiriWorkspaceLayoutBool(index, field, value) => {
                self.update_niri_workspace_layout_bool(index, field, value);
                Task::none()
            }
            Message::NiriWorkspaceLayoutClear(index) => {
                self.clear_niri_workspace_layout(index);
                Task::none()
            }
            Message::NiriWindowRuleAdd => {
                self.add_niri_window_rule();
                Task::none()
            }
            Message::NiriWindowRuleDelete(index) => {
                self.delete_niri_window_rule(index);
                Task::none()
            }
            Message::NiriWindowRuleText(index, field, value) => {
                self.update_niri_window_rule_text(index, field, &value);
                Task::none()
            }
            Message::NiriWindowRuleBool(index, field, value) => {
                self.update_niri_window_rule_bool(index, field, value);
                Task::none()
            }
            Message::NiriWindowRuleExcludeAdd(index) => {
                self.add_niri_window_rule_exclude(index);
                Task::none()
            }
            Message::NiriWindowRuleExcludeDelete(rule, exclude) => {
                self.delete_niri_window_rule_exclude(rule, exclude);
                Task::none()
            }
            Message::NiriWindowRuleExcludeText(rule, exclude, field, value) => {
                self.update_niri_window_rule_exclude_text(rule, exclude, field, &value);
                Task::none()
            }
            Message::NiriWindowRuleExcludeBool(rule, exclude, field, value) => {
                self.update_niri_window_rule_exclude_bool(rule, exclude, field, value);
                Task::none()
            }
            Message::NiriLayerRuleAdd => {
                self.add_niri_layer_rule();
                Task::none()
            }
            Message::NiriLayerRuleDelete(index) => {
                self.delete_niri_layer_rule(index);
                Task::none()
            }
            Message::NiriLayerRuleText(index, field, value) => {
                self.update_niri_layer_rule_text(index, field, &value);
                Task::none()
            }
            Message::NiriLayerRuleBool(index, field, value) => {
                self.update_niri_layer_rule_bool(index, field, value);
                Task::none()
            }
            Message::NiriLayerRuleExcludeAdd(index) => {
                self.add_niri_layer_rule_exclude(index);
                Task::none()
            }
            Message::NiriLayerRuleExcludeDelete(rule, exclude) => {
                self.delete_niri_layer_rule_exclude(rule, exclude);
                Task::none()
            }
            Message::NiriLayerRuleExcludeText(rule, exclude, field, value) => {
                self.update_niri_layer_rule_exclude_text(rule, exclude, field, &value);
                Task::none()
            }
            Message::NiriLayerRuleExcludeBool(rule, exclude, field, value) => {
                self.update_niri_layer_rule_exclude_bool(rule, exclude, field, value);
                Task::none()
            }
            Message::NiriDebugFlag(key, value) => {
                self.update_niri_debug(&key, value);
                Task::none()
            }
            Message::NiriDebugText(key, value) => {
                self.update_niri_debug_text(&key, &value);
                Task::none()
            }
            Message::OpenAshellButtons => {
                self.open_child(WindowKind::AshellButtons, (680.0, 560.0))
            }
            Message::ButtonAdd => {
                self.add_button();
                Task::none()
            }
            Message::ButtonDelete(index) => {
                self.delete_button(index);
                Task::none()
            }
            Message::ButtonText(index, field, value) => {
                self.update_button(index, field, &value);
                Task::none()
            }
            Message::CustomModuleAdd => {
                self.add_custom_module();
                Task::none()
            }
            Message::CustomModuleText(index, field, value) => {
                self.update_custom_module(index, field, &value);
                Task::none()
            }
            Message::CustomModuleDelete(index) => {
                if self.is_pending_operation(Component::Ashell) {
                    Task::none()
                } else {
                    self.open_confirm(ConfirmKind::DeleteCustomModule {
                        index,
                        generation: self.custom_module_generation,
                    })
                }
            }
            Message::CustomModuleMove(index, direction) => {
                self.move_custom_module(index, direction);
                Task::none()
            }
            Message::Confirm(id) => self.confirm(id),
            Message::Cancel(id) => {
                match self.windows.get(&id).copied() {
                    Some(WindowKind::Confirm(ConfirmKind::ApplyAwwwSession)) => {
                        self.awww_session_payloads.remove(&id);
                    }
                    Some(WindowKind::Confirm(ConfirmKind::Overwrite(Component::Niri))) => {
                        self.overwrite_payloads.remove(&id);
                    }
                    Some(WindowKind::AwwwPicker) => {
                        self.awww_pickers.remove(&id);
                        if self.awww_picker == Some(id) {
                            self.awww_picker = self.awww_pickers.keys().next_back().copied();
                        }
                    }
                    _ => {}
                }
                window::close(id)
            }
            Message::Quit => {
                if self.has_pending_work() {
                    self.shutdown_refused = true;
                    Task::none()
                } else if self.any_dirty() {
                    self.shutdown_refused = false;
                    self.open_confirm(ConfirmKind::DiscardAndQuit)
                } else {
                    self.shutdown_refused = false;
                    iced::exit()
                }
            }
        }
    }

    /// Replace detection results and hide an unavailable active section.
    pub fn set_detection(&mut self, detection: Detection) {
        let _ = self.replace_detection(detection);
    }

    fn replace_detection(&mut self, detection: Detection) -> Task<Message> {
        self.detection_generation = self.detection_generation.wrapping_add(1);
        self.detection = detection;
        self.validation_cache.clear();
        self.clear_all_validations();
        self.clear_pending_awww();
        self.clear_pending_awww_session();
        if self.settings.pending.is_none() && !self.settings.dirty() {
            self.refresh_settings_state();
        }
        if !self.section_available() {
            self.section = Section::Overview;
        }
        self.request_niri_version()
    }

    fn request_niri_version(&mut self) -> Task<Message> {
        let niri = if self.detection.is_available(Component::Niri) {
            self.detection.niri.clone()
        } else {
            None
        };
        let Some(niri) = niri else {
            self.niri_version_generation = self.niri_version_generation.wrapping_add(1);
            self.niri_version_probe = None;
            self.niri_version = None;
            return Task::none();
        };
        if self
            .niri_version_probe
            .as_ref()
            .is_some_and(|(probed, _)| probed == &niri)
        {
            return Task::none();
        }
        self.niri_version_generation = self.niri_version_generation.wrapping_add(1);
        let generation = self.niri_version_generation;
        self.niri_version = None;
        self.niri_version_probe = Some((niri.clone(), generation));
        let timeout = self.niri_version_timeout;
        let fallback = Message::NiriVersionLoaded {
            generation,
            version: None,
        };
        self.spawn_job(
            move || Message::NiriVersionLoaded {
                generation,
                version: query_niri_version(&niri, timeout),
            },
            fallback,
        )
    }

    /// Override the niri version probe timeout in tests.
    #[doc(hidden)]
    pub fn set_niri_version_timeout_for_test(&mut self, timeout: Duration) {
        self.niri_version_timeout = timeout;
    }

    /// Last resolved niri version, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn niri_version(&self) -> Option<&str> {
        self.niri_version.as_deref()
    }

    /// Override the awww runtime timeout in tests.
    #[doc(hidden)]
    pub fn set_awww_timeout_for_test(&mut self, timeout: Duration) {
        self.awww_timeout = timeout;
    }

    /// Override XDG roots used by the Apps cache in tests.
    #[doc(hidden)]
    pub fn set_apps_data_roots(&mut self, data_home: Option<PathBuf>, data_dirs: Vec<PathBuf>) {
        self.apps_roots = Some((data_home, data_dirs));
    }

    /// Number of Apps cache loads or MIME refreshes, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn apps_cache_loads(&self) -> u64 {
        self.apps_cache_loads
    }

    /// Number of desktop-entry index builds, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn apps_index_builds(&self) -> u64 {
        self.apps_index_builds
    }

    /// Number of MIME-only cache refreshes, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn apps_mime_refreshes(&self) -> u64 {
        self.apps_mime_refreshes
    }

    /// Whether an Apps discovery or MIME refresh worker is pending.
    #[doc(hidden)]
    #[must_use]
    pub fn apps_loading(&self) -> bool {
        self.apps_load_pending.is_some()
    }

    /// Cached effective mimeapps defaults, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn apps_defaults(&self) -> Option<&MimeappsValues> {
        self.apps_cache.as_ref().map(|cache| &cache.values)
    }

    /// Pending load worker id, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn apps_load_pending_id_for_test(&self) -> Option<u64> {
        self.apps_load_pending
    }

    /// Pending write worker id, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn apps_write_pending_id_for_test(&self) -> Option<u64> {
        self.apps_write_pending
    }

    /// Cloned Apps cache, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn apps_cache_for_test(&self) -> Option<AppsCache> {
        self.apps_cache.clone()
    }

    /// Rendered Apps view data derived from the cache, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn apps_view_snapshot(&self) -> Option<AppsViewSnapshot> {
        let cache = self.apps_cache.as_ref()?;
        let (start, end, pages, page) = cache.page_slice(self.apps_page);
        let rows = cache.filtered.get(start..end).unwrap_or_default();
        Some(AppsViewSnapshot {
            role_current: cache.roles.iter().map(|row| row.current.clone()).collect(),
            role_options: cache
                .roles
                .iter()
                .map(|row| row.options.as_ref().to_vec())
                .collect(),
            filtered_mimes: cache
                .filtered
                .iter()
                .map(|&index| cache.mime_rows[index].mime.clone())
                .collect(),
            page_mimes: rows
                .iter()
                .map(|&index| cache.mime_rows[index].mime.clone())
                .collect(),
            page_current: rows
                .iter()
                .map(|&index| cache.mime_rows[index].current.clone())
                .collect(),
            page_options: rows
                .iter()
                .map(|&index| cache.mime_rows[index].options.as_ref().to_vec())
                .collect(),
            page,
            pages,
        })
    }

    /// Cached Veila JSON tree, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn veila_json(&self) -> Option<&JsonValue> {
        self.veila_form.as_ref().map(|form| &form.json)
    }

    /// Render the active content view for tests without exposing widgets.
    #[doc(hidden)]
    pub fn render_content_for_test(&self) {
        let _ = self.view_content(self.layout_mode());
    }

    /// Current section, exposed for tests.
    #[must_use]
    pub fn section(&self) -> Section {
        self.section
    }

    /// Feature configuration path used by the Settings page.
    #[doc(hidden)]
    #[must_use]
    pub fn settings_path(&self) -> &Path {
        &self.settings.path
    }

    /// Persisted feature flags, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn settings_config(&self) -> &SystemConfig {
        &self.settings.config
    }

    /// Draft feature flags, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn settings_draft(&self) -> &SystemConfig {
        &self.settings.draft
    }

    /// Feature configuration load error, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn settings_load_error(&self) -> Option<&str> {
        self.settings.load_error.as_deref()
    }

    /// Settings apply error, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn settings_error(&self) -> Option<&str> {
        self.settings.error.as_deref()
    }

    /// Settings apply notice, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn settings_notice(&self) -> Option<&str> {
        self.settings.notice.as_deref()
    }

    /// Whether a feature settings apply worker is pending.
    #[doc(hidden)]
    #[must_use]
    pub fn settings_pending(&self) -> bool {
        self.settings.pending.is_some()
    }

    /// Override the home directory used by the GUI theming and wallpaper
    /// marker helpers in tests.
    #[doc(hidden)]
    pub fn set_home_for_test(&mut self, home: PathBuf) {
        self.home = Some(home);
        self.appearance_fingerprint = None;
        self.appearance_refresh_fingerprint = None;
    }

    /// Override the config root used by appearance and theming probes in tests.
    #[doc(hidden)]
    pub fn set_appearance_config_home_for_test(&mut self, config_home: PathBuf) {
        self.appearance_config_home = Some(config_home);
        self.appearance_fingerprint = None;
        self.appearance_refresh_fingerprint = None;
    }

    /// Override the home directory used by the GUI theming section in tests.
    #[doc(hidden)]
    pub fn set_theming_home_for_test(&mut self, home: PathBuf) {
        self.set_home_for_test(home);
        let _ = self.refresh_theming_data();
    }

    /// Re-read GTK4 appearance files synchronously for tests.
    #[doc(hidden)]
    pub fn reload_system_appearance_for_test(&mut self) {
        let appearance = system_appearance_for_config_home(
            self.home.as_deref(),
            self.appearance_config_home.as_deref(),
        );
        let fingerprint = appearance_fingerprint_for_config_home(
            self.home.as_deref(),
            self.appearance_config_home.as_deref(),
        );
        let _ = self.apply_system_appearance(appearance);
        self.appearance_fingerprint = Some(fingerprint);
        self.appearance_refresh_fingerprint = None;
    }

    /// Whether a window is tracked as maximized, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn window_maximized_for_test(&self, id: window::Id) -> bool {
        self.window_maximized.get(&id).copied().unwrap_or(false)
    }

    /// Current responsive layout mode, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn layout_mode_for_test(&self) -> LayoutMode {
        self.layout_mode()
    }

    /// Override the main-window width without a compositor, for tests.
    #[doc(hidden)]
    pub fn set_main_window_width_for_test(&mut self, width: f32) {
        self.main_window_width = width;
    }

    /// Current monotonic appearance generation, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn appearance_generation_for_test(&self) -> u64 {
        self.appearance_generation
    }

    /// Current theming data generation, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn theming_data_generation_for_test(&self) -> u64 {
        self.theming_data_generation
    }

    /// Whether a theming refresh result is still pending, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn theming_refresh_pending_for_test(&self) -> bool {
        self.theming.refresh_pending
    }

    /// Number of appearance state applications, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn appearance_apply_count_for_test(&self) -> u64 {
        self.appearance_apply_count
    }

    /// Active header bar button layout, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn header_button_layout_for_test(&self) -> WindowButtonLayout {
        self.system_appearance.buttons.clone()
    }

    /// Render one window view for tests.
    #[doc(hidden)]
    pub fn render_window_for_test(&self, id: window::Id) {
        let _ = self.view(id);
    }

    /// Main window ID for tests that do not open a real window.
    #[doc(hidden)]
    #[must_use]
    pub fn main_window_id_for_test(&self) -> Option<window::Id> {
        self.main_window
    }

    /// Current theming status, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn theming_status(&self) -> Option<&ThemingStatus> {
        self.theming.status.as_ref()
    }

    /// Current palette snapshot, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn theming_snapshot(&self) -> Option<&ThemeSnapshot> {
        self.theming.snapshot.as_ref()
    }

    /// Last theming apply report, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn theming_report(&self) -> Option<&ThemeApplyReport> {
        self.theming.report.as_ref()
    }

    /// Current theming error, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn theming_error(&self) -> Option<&str> {
        self.theming.error.as_deref()
    }

    /// Current theming notice, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn theming_notice(&self) -> Option<&str> {
        self.theming.notice.as_deref()
    }

    /// Current minimize toggle value, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn theming_show_minimize(&self) -> bool {
        self.theming.window_buttons.minimize
    }

    /// Theming window-control toggles, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn theming_window_buttons(&self) -> WindowButtons {
        self.theming.window_buttons
    }

    /// Whether a theming apply worker is pending.
    #[doc(hidden)]
    #[must_use]
    pub fn theming_pending(&self) -> bool {
        self.theming.pending_apply.is_some()
    }

    /// Current GUI theme, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn current_theme(&self) -> Theme {
        self.resolved_theme.clone()
    }

    /// Current locale, exposed for tests.
    #[must_use]
    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// Last Applications error, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn apps_error(&self) -> Option<&str> {
        self.apps_error.as_deref()
    }

    /// Main window id, exposed for tests.
    #[must_use]
    pub fn main_window(&self) -> Option<window::Id> {
        self.main_window
    }

    /// Last validation result, exposed for tests.
    #[must_use]
    pub fn validation(&self) -> Option<&ValidationState> {
        self.section
            .component()
            .and_then(|component| self.validation_for(component))
            .or(self.validation.as_ref())
    }

    /// Whether any background operation is still running.
    #[doc(hidden)]
    #[must_use]
    pub fn has_pending_work(&self) -> bool {
        !self.pending_operations.is_empty()
            || self.apps_write_pending.is_some()
            || self.apps_load_pending.is_some()
            || self.theming.pending_apply.is_some()
            || self.settings.pending.is_some()
    }

    /// Whether the last close or quit request was refused because work is pending.
    #[doc(hidden)]
    #[must_use]
    pub fn shutdown_refused(&self) -> bool {
        self.shutdown_refused
    }

    /// Whether an overwrite confirmation still carries a pending wallpaper request.
    #[doc(hidden)]
    #[must_use]
    pub fn has_pending_awww(&self) -> bool {
        self.pending_awww.is_some()
            || self
                .overwrite_payloads
                .values()
                .any(|payload| payload.is_some())
    }

    /// Custom-module generation used to pin delete confirmations in tests.
    #[doc(hidden)]
    #[must_use]
    pub fn custom_module_generation(&self) -> u64 {
        self.custom_module_generation
    }

    /// Pending operation phase for one component, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn pending_phase(&self, component: Component) -> Option<PendingPhase> {
        self.pending_operations
            .get(&component)
            .map(|pending| pending.phase)
    }

    /// Whether one component has an operation in flight.
    #[doc(hidden)]
    #[must_use]
    pub fn is_pending_operation(&self, component: Component) -> bool {
        self.pending_operations.contains_key(&component)
    }

    /// Active operation id for one component, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn pending_operation_id(&self, component: Component) -> Option<u64> {
        self.pending_operations
            .get(&component)
            .map(|pending| pending.id)
    }

    /// Whether a debounced draft render is waiting for one component.
    #[doc(hidden)]
    #[must_use]
    pub fn draft_render_pending(&self, component: Component) -> bool {
        self.draft_render_pending.contains(&component)
    }

    /// Number of completed draft renders for one component, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn draft_render_count(&self, component: Component) -> u64 {
        self.draft_render_count
            .get(&component)
            .copied()
            .unwrap_or(0)
    }

    /// Edit generation used as the trailing-debounce subscription key.
    #[doc(hidden)]
    #[must_use]
    pub fn draft_render_generation(&self) -> u64 {
        self.draft_edit_generation
    }

    /// Number of TOML baseline cache builds for one component, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn form_cache_builds(&self, component: Component) -> u64 {
        self.form_cache_builds.get(&component).copied().unwrap_or(0)
    }

    /// Execute and deliver one deferred test operation.
    #[doc(hidden)]
    pub fn run_next_operation(&mut self) -> bool {
        let Some(queued) = (match &mut self.operation_runtime {
            OperationRuntime::TestManual { jobs } => jobs.pop_front(),
            _ => None,
        }) else {
            return false;
        };
        let message = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (queued.job)()))
            .unwrap_or(queued.fallback);
        let _ = self.update(message);
        true
    }

    /// Wait for and deliver one real worker-thread operation in tests.
    #[doc(hidden)]
    pub fn wait_for_operation(&mut self, timeout: Duration) -> bool {
        let message = {
            let OperationRuntime::TestThreaded { receivers } = &mut self.operation_runtime else {
                return false;
            };
            let Some(receiver) = receivers.pop_front() else {
                return false;
            };
            match receiver.recv_timeout(timeout) {
                Ok(message) => message,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    receivers.push_front(receiver);
                    return false;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return false,
            }
        };
        let _ = self.update(message);
        true
    }

    /// Whether one component has unsaved edits.
    pub fn is_dirty(&mut self, component: Component) -> bool {
        self.flush_component_draft(component);
        self.is_dirty_for_view(component)
    }

    fn is_dirty_for_view(&self, component: Component) -> bool {
        self.editors
            .get(&component)
            .is_some_and(|editor| editor.dirty)
            || self.draft_render_pending.contains(&component)
    }

    /// Current draft bytes for one component, exposed for tests.
    pub fn draft(&mut self, component: Component) -> Option<&[u8]> {
        self.flush_component_draft(component);
        self.editors
            .get(&component)
            .map(|editor| editor.draft.as_slice())
    }

    /// Last apply notice for one component.
    #[must_use]
    pub fn notice(&self, component: Component) -> Option<&str> {
        self.editors
            .get(&component)
            .and_then(|editor| editor.notice.as_deref())
    }

    /// Current legacy wallpaper path, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn awww_path_for_test(&self) -> &str {
        self.awww_path.as_str()
    }

    /// Current awww-session image path, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn awww_session_path_for_test(&self) -> &str {
        self.awww_session_path.as_str()
    }

    /// Visible awww error, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn awww_error(&self) -> Option<&str> {
        self.awww_error.as_deref()
    }

    /// Visible awww notice, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn awww_notice(&self) -> Option<&str> {
        self.awww_notice.as_deref()
    }

    /// Visible FeralOS awww-session error, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn awww_session_error(&self) -> Option<&str> {
        self.awww_session_error.as_deref()
    }

    /// Visible FeralOS awww-session notice, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn awww_session_notice(&self) -> Option<&str> {
        self.awww_session_notice.as_deref()
    }

    /// Current wallpaper picker directory, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn awww_picker_dir_for_test(&self) -> &Path {
        self.active_picker_state()
            .map_or(Path::new("/"), |state| state.dir.as_path())
    }

    /// Current wallpaper picker entries, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn awww_picker_entries_for_test(&self) -> &[PathBuf] {
        self.active_picker_state()
            .map_or(&[], |state| state.entries.as_slice())
    }

    fn active_picker_state(&self) -> Option<&PickerState> {
        self.awww_picker
            .and_then(|id| self.awww_pickers.get(&id))
            .or_else(|| self.awww_pending_pickers.back())
    }

    /// Current wallpaper picker directory for one window, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn awww_picker_dir_for_window_for_test(&self, id: window::Id) -> Option<&Path> {
        self.awww_pickers.get(&id).map(|state| state.dir.as_path())
    }

    /// Current wallpaper picker entries for one window, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn awww_picker_entries_for_window_for_test(&self, id: window::Id) -> Option<&[PathBuf]> {
        self.awww_pickers
            .get(&id)
            .map(|state| state.entries.as_slice())
    }

    /// Whether a FeralOS awww-session confirmation is pending, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn has_pending_awww_session(&self) -> bool {
        self.awww_session_pending.is_some() || !self.awww_session_payloads.is_empty()
    }

    /// Initial read error for one component, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn read_error(&self, component: Component) -> Option<&str> {
        self.editors
            .get(&component)
            .and_then(|editor| editor.read_error.as_deref())
    }

    /// Override the preferences file used by language selection in tests.
    #[doc(hidden)]
    pub fn set_preferences_path_for_test(&mut self, path: PathBuf) {
        if let Ok(paths) = &mut self.paths {
            paths.preferences = path;
        }
    }

    /// Raw Ashell input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn ashell_raw_text(&self, field: AshellField) -> Option<&str> {
        self.ashell_form
            .as_ref()
            .and_then(|form| form.raw.get(&ashell_raw_key(field)))
            .map(|(_, value)| value.as_str())
    }

    /// Raw Greetd input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn greetd_raw_text(&self, field: GreetdField) -> Option<&str> {
        self.greetd_form
            .as_ref()
            .and_then(|form| form.raw.get(&greetd_raw_key(field)))
            .map(|(_, value)| value.as_str())
    }

    /// Raw ReGreet input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn regreet_raw_text(&self, field: RegreetField) -> Option<&str> {
        self.regreet_form
            .as_ref()
            .and_then(|form| form.raw.get(&regreet_raw_key(field)))
            .map(|(_, value)| value.as_str())
    }

    /// Raw Niri field input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn niri_raw_text(&self, field: NiriField) -> Option<&str> {
        self.niri_form
            .as_ref()
            .and_then(|form| form.raw_main.get(&niri_raw_key(field)))
            .map(|(_, value)| value.as_str())
    }

    /// Raw Niri spawn input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn niri_spawn_raw_text(&self, index: usize) -> Option<&str> {
        self.niri_form
            .as_ref()
            .and_then(|form| form.raw_spawn.get(&index))
            .map(String::as_str)
    }

    /// Raw Niri bind actions input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn niri_bind_actions_raw_text(&self, index: usize) -> Option<&str> {
        self.niri_form
            .as_ref()
            .and_then(|form| form.raw_bind_actions.get(&index))
            .map(String::as_str)
    }

    /// Raw Niri window rule input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn niri_window_rule_raw_text(
        &self,
        index: usize,
        field: NiriWindowRuleField,
    ) -> Option<&str> {
        self.niri_form
            .as_ref()
            .and_then(|form| form.raw_window_rules.get(&(index, field)))
            .map(String::as_str)
    }

    /// Raw Niri layer rule input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn niri_layer_rule_raw_text(
        &self,
        index: usize,
        field: NiriLayerRuleField,
    ) -> Option<&str> {
        self.niri_form
            .as_ref()
            .and_then(|form| form.raw_layer_rules.get(&(index, field)))
            .map(String::as_str)
    }

    /// Raw Niri output input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn niri_output_raw_text(&self, index: usize, field: NiriOutputField) -> Option<&str> {
        self.niri_form
            .as_ref()
            .and_then(|form| form.raw_outputs.get(&(index, field)))
            .map(String::as_str)
    }

    /// Raw Niri output layout input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn niri_output_layout_raw_text(
        &self,
        index: usize,
        field: NiriLayoutField,
    ) -> Option<&str> {
        self.niri_form
            .as_ref()
            .and_then(|form| form.raw_output_layouts.get(&(index, field)))
            .map(String::as_str)
    }

    /// Raw Niri workspace layout input text, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn niri_workspace_layout_raw_text(
        &self,
        index: usize,
        field: NiriLayoutField,
    ) -> Option<&str> {
        self.niri_form
            .as_ref()
            .and_then(|form| form.raw_workspace_layouts.get(&(index, field)))
            .map(String::as_str)
    }

    /// Visible form error for one component, exposed for tests.
    pub fn form_error(&mut self, component: Component) -> Option<&str> {
        self.flush_component_draft(component);
        match component {
            Component::Ashell => self
                .ashell_form
                .as_ref()
                .and_then(|form| form.error.as_deref()),
            Component::Niri => self
                .niri_form
                .as_ref()
                .and_then(|form| form.error.as_deref()),
            Component::Greetd => self
                .greetd_form
                .as_ref()
                .and_then(|form| form.error.as_deref()),
            Component::Regreet => self
                .regreet_form
                .as_ref()
                .and_then(|form| form.error.as_deref()),
            Component::Veila => self
                .veila_form
                .as_ref()
                .and_then(|form| form.error.as_deref()),
            Component::Stasis => self
                .stasis_form
                .as_ref()
                .and_then(|form| form.error.as_deref()),
            Component::Raffi => self
                .raffi_form
                .as_ref()
                .and_then(|form| form.error.as_deref()),
            Component::LogNotify => self
                .log_notify_form
                .as_ref()
                .and_then(|form| form.error.as_deref()),
            Component::Awww | Component::AwwwSession => None,
        }
    }

    /// Install a draft for tests and future section editors.
    #[doc(hidden)]
    pub fn set_draft(&mut self, component: Component, draft: Vec<u8>) {
        self.ensure_editor(component);
        self.validation_cache.remove(&component);
        self.draft_render_pending.remove(&component);
        if let Some(editor) = self.editors.get_mut(&component) {
            editor.draft = draft;
            editor.dirty = editor.draft != editor.original;
            editor.notice = None;
        }
        if component == Component::Ashell {
            self.rebuild_ashell_form();
        }
        if component == Component::Niri {
            self.clear_pending_awww();
            self.rebuild_niri_form();
        }
        if component == Component::Greetd {
            self.rebuild_greetd_form();
        }
        if component == Component::Regreet {
            self.rebuild_regreet_form();
        }
        if component == Component::Veila {
            self.rebuild_veila_form();
        }
        if component == Component::Stasis {
            self.rebuild_stasis_form();
        }
        if component == Component::Raffi {
            self.rebuild_raffi_form();
        }
        if component == Component::LogNotify {
            self.rebuild_log_notify_form();
        }
    }

    fn toggle_window_maximized(&mut self, id: window::Id) -> Task<Message> {
        let maximized = !self.window_maximized.get(&id).copied().unwrap_or(false);
        self.window_maximized.insert(id, maximized);
        window::maximize(id, maximized)
    }

    fn check_window_maximized(&self, id: window::Id) -> Task<Message> {
        window::is_maximized(id).map(move |maximized| Message::WindowMaximizedLoaded {
            window: id,
            maximized,
        })
    }

    fn request_window_close(&mut self, id: window::Id) -> Task<Message> {
        match self.windows.get(&id).copied() {
            Some(WindowKind::Main) if self.has_pending_work() => {
                self.shutdown_refused = true;
                Task::none()
            }
            Some(WindowKind::Main) if self.any_dirty() => {
                self.shutdown_refused = false;
                self.open_confirm(ConfirmKind::DiscardAndQuit)
            }
            _ => {
                self.shutdown_refused = false;
                window::close(id)
            }
        }
    }

    fn open_child(&self, kind: WindowKind, size: (f32, f32)) -> Task<Message> {
        let (_, open) = window::open(child_window_settings(&self.system_appearance, size));
        open.map(move |id| Message::ChildOpened(id, kind))
    }

    fn open_confirm(&self, kind: ConfirmKind) -> Task<Message> {
        self.open_child(WindowKind::Confirm(kind), (480.0, 280.0))
    }

    fn clear_pending_awww(&mut self) {
        self.pending_awww = None;
        self.overwrite_payloads
            .retain(|_, payload| payload.is_none());
    }

    fn clear_pending_awww_session(&mut self) {
        self.awww_session_pending = None;
        self.awww_session_payloads.clear();
    }

    fn confirm(&mut self, id: window::Id) -> Task<Message> {
        let Some(WindowKind::Confirm(kind)) = self.windows.get(&id).copied() else {
            return Task::none();
        };
        let close = window::close(id);
        match kind {
            ConfirmKind::Overwrite(component) => {
                let request = if component == Component::Niri {
                    let Some(payload) = self.overwrite_payloads.remove(&id) else {
                        self.awww_error = Some(self.tr("awww-superseded", &[]));
                        return close;
                    };
                    match payload {
                        Some(PendingAwww::Apply {
                            awww,
                            image,
                            resize,
                        }) => ApplyRequest::AwwwConfirm {
                            awww,
                            image,
                            resize,
                        },
                        Some(PendingAwww::Remove) => ApplyRequest::AwwwRemove,
                        None => ApplyRequest::Overwrite,
                    }
                } else {
                    ApplyRequest::Overwrite
                };
                let task = self.start_apply(component, true, request);
                Task::batch([close, task])
            }
            ConfirmKind::ResetDefaults(component) => {
                if self.is_pending_operation(component) {
                    return close;
                }
                if !self.component_available(component) {
                    self.set_validation(
                        component,
                        Err("Component is disabled or unavailable.".to_owned()),
                    );
                    return close;
                }
                self.set_draft(component, Vec::new());
                Task::batch([close, self.apply_component(component, false)])
            }
            ConfirmKind::DeleteCustomModule { index, generation } => {
                if self.is_pending_operation(Component::Ashell) {
                    return close;
                }
                if !self.component_available(Component::Ashell) {
                    self.set_validation(
                        Component::Ashell,
                        Err("Component is disabled or unavailable.".to_owned()),
                    );
                    return close;
                }
                if generation != self.custom_module_generation {
                    return close;
                }
                self.delete_custom_module(index);
                Task::batch([close, self.apply_component(Component::Ashell, false)])
            }
            ConfirmKind::ApplyTheming => {
                if self.theming.pending_apply.is_some() {
                    return close;
                }
                let task = self.start_theming_apply();
                Task::batch([close, task])
            }
            ConfirmKind::ApplyAwwwSession => {
                if self.is_pending_operation(Component::AwwwSession) {
                    self.awww_session_payloads.remove(&id);
                    return close;
                }
                let Some(request) = self.awww_session_payloads.remove(&id) else {
                    let superseded = self.tr("awww-superseded", &[]);
                    self.awww_session_error =
                        Some(self.tr("awww-session-error", &[("error", superseded.as_str())]));
                    return close;
                };
                if !self.detection.is_available(Component::AwwwSession) {
                    self.awww_session_error = Some(self.tr("awww-session-not-found", &[]));
                    return close;
                }
                let Some(awww) = self.detection.awww_session.clone() else {
                    self.awww_session_error = Some(self.tr("awww-session-not-found", &[]));
                    return close;
                };
                let id = self.allocate_operation_id();
                let task = self.begin_awww_session_runtime(id, awww, request.image, request.resize);
                Task::batch([close, task])
            }
            ConfirmKind::ApplySettings => {
                if self.settings.pending.is_some() || !self.settings.dirty() {
                    return close;
                }
                let task = self.start_settings_apply();
                Task::batch([close, task])
            }
            ConfirmKind::DiscardAndQuit => {
                if self.has_pending_work() {
                    self.shutdown_refused = true;
                    return close;
                }
                self.editors.clear();
                self.settings.draft = self.settings.config.clone();
                self.theming.window_buttons = self.theming.window_buttons_baseline;
                Task::batch([close, iced::exit()])
            }
        }
    }

    fn ensure_editor(&mut self, component: Component) {
        if self.editors.contains_key(&component) {
            return;
        }
        let editor = self.load_editor(component);
        self.editors.insert(component, editor);
        if component == Component::Ashell {
            self.rebuild_ashell_form();
        }
        if component == Component::Niri {
            self.rebuild_niri_form();
        }
        if component == Component::Greetd {
            self.rebuild_greetd_form();
        }
        if component == Component::Regreet {
            self.rebuild_regreet_form();
        }
        if component == Component::Veila {
            self.rebuild_veila_form();
        }
        if component == Component::Stasis {
            self.rebuild_stasis_form();
        }
        if component == Component::Raffi {
            self.rebuild_raffi_form();
        }
        if component == Component::LogNotify {
            self.rebuild_log_notify_form();
        }
    }

    fn reload_component(&mut self, component: Component) -> Task<Message> {
        let editor = self.load_editor(component);
        self.editors.insert(component, editor);
        self.clear_validation(component);
        self.validation_cache.remove(&component);
        if component == Component::Ashell {
            self.rebuild_ashell_form();
            return self.request_theming_refresh(false, false);
        }
        if component == Component::Niri {
            self.clear_pending_awww();
            self.rebuild_niri_form();
        }
        if component == Component::Greetd {
            self.rebuild_greetd_form();
        }
        if component == Component::Regreet {
            self.rebuild_regreet_form();
        }
        if component == Component::Veila {
            self.rebuild_veila_form();
        }
        if component == Component::Stasis {
            self.rebuild_stasis_form();
        }
        if component == Component::Raffi {
            self.rebuild_raffi_form();
        }
        if component == Component::LogNotify {
            self.rebuild_log_notify_form();
        }
        Task::none()
    }

    fn open_theming(&mut self) -> Task<Message> {
        if !self.theming_available() {
            return Task::none();
        }
        self.section = Section::Theming;
        self.request_theming_refresh(false, false)
    }

    fn reload_theming(&mut self) -> Task<Message> {
        self.theming.report = None;
        self.theming.notice = None;
        self.request_theming_refresh(true, false)
    }

    fn refresh_settings_state(&mut self) {
        let loaded = SettingsState::load(&self.settings.path);
        self.settings.source = loaded.source;
        self.settings.original = loaded.original;
        self.settings.config = loaded.config;
        self.settings.draft = loaded.draft;
        self.settings.load_error = loaded.load_error;
    }

    fn reload_settings(&mut self) -> Task<Message> {
        if self.settings.pending.is_some() {
            return Task::none();
        }
        self.refresh_settings_state();
        self.settings.notice = None;
        self.settings.error = None;
        let refresh = self.request_theming_refresh(false, false);
        let path = self.settings.path.clone();
        let detection = self.detection.clone().reload_settings(&path);
        let detection_task = self.replace_detection(detection);
        Task::batch([refresh, detection_task])
    }

    fn request_settings_apply(&mut self) -> Task<Message> {
        if self.settings.pending.is_some()
            || self.settings.load_error.is_some()
            || !self.settings.dirty()
        {
            return Task::none();
        }
        self.open_confirm(ConfirmKind::ApplySettings)
    }

    fn start_settings_apply(&mut self) -> Task<Message> {
        if self.settings.pending.is_some() {
            return Task::none();
        }
        let proposed =
            match system_config::update_features(&self.settings.source, &self.settings.draft) {
                Ok(proposed) => proposed,
                Err(error) => {
                    let message = self.settings_apply_failed(&error.to_string());
                    self.settings.error = Some(message);
                    self.settings.notice = None;
                    return Task::none();
                }
            };
        let id = self.allocate_operation_id();
        self.settings.pending = Some(id);
        self.settings.notice = None;
        self.settings.error = None;
        let path = self.settings.path.clone();
        let original = self.settings.original.clone();
        let proposed_bytes = proposed.into_bytes();
        let fallback = Message::SettingsApplyFinished {
            id,
            result: Err("feature settings worker failed".to_owned()),
        };
        self.spawn_job(
            move || {
                let result =
                    system_config::apply_system_config(&path, &original, &proposed_bytes, false)
                        .map_err(|error| error.to_string());
                Message::SettingsApplyFinished { id, result }
            },
            fallback,
        )
    }

    fn handle_settings_apply_finished(
        &mut self,
        id: u64,
        result: Result<ApplyOutcome, String>,
    ) -> Task<Message> {
        if self.settings.pending != Some(id) {
            return Task::none();
        }
        self.settings.pending = None;
        match result {
            Ok(_) => {
                self.settings.notice = Some(self.tr("settings-applied", &[]));
                self.settings.error = None;
                self.refresh_settings_state();
                let refresh = self.request_theming_refresh(false, false);
                let path = self.settings.path.clone();
                let detection = self.detection.clone().reload_settings(&path);
                let detection_task = self.replace_detection(detection);
                Task::batch([refresh, detection_task])
            }
            Err(error) => {
                let message = self.settings_apply_failed(&error);
                self.settings.notice = None;
                self.settings.error = Some(message);
                Task::none()
            }
        }
    }

    fn settings_apply_failed(&self, error: &str) -> String {
        self.tr("settings-apply-failed", &[("error", error)])
    }

    fn bump_appearance_generation(&mut self) -> u64 {
        self.appearance_generation = self.appearance_generation.wrapping_add(1);
        self.appearance_generation
    }

    fn invalidate_focus_refresh(&mut self) {
        self.appearance_refresh_generation = None;
        self.appearance_refresh_fingerprint = None;
        self.appearance_refresh_queued = false;
    }

    fn apply_initial_theming(&mut self, appearance: Gtk4Appearance) -> Task<Message> {
        let data = compute_theming_data_with_appearance(
            self.home.clone(),
            self.component_path(Component::Ashell),
            self.theming.window_buttons_baseline,
            self.appearance_config_home.as_deref(),
            appearance,
        );
        let edit_generation = self.theming.window_buttons_edit_generation;
        self.apply_theming_data(data, false, false, edit_generation, true)
    }

    /// Apply startup theming with an already-read appearance, exposed for tests.
    #[doc(hidden)]
    pub fn apply_initial_theming_for_test(&mut self, appearance: Gtk4Appearance) -> Task<Message> {
        self.apply_initial_theming(appearance)
    }

    fn refresh_theming_data(&mut self) -> Task<Message> {
        self.theming_data_generation = self.theming_data_generation.wrapping_add(1);
        self.theming.refresh_pending = false;
        self.invalidate_focus_refresh();
        let _ = self.bump_appearance_generation();
        let data = compute_theming_data(
            self.home.clone(),
            self.component_path(Component::Ashell),
            self.theming.window_buttons_baseline,
            self.appearance_config_home.clone(),
        );
        let edit_generation = self.theming.window_buttons_edit_generation;
        self.apply_theming_data(data, false, false, edit_generation, true)
    }

    fn request_system_appearance_refresh(&mut self) -> Task<Message> {
        if self.theming.pending_apply.is_some() {
            return Task::none();
        }
        if self.appearance_refresh_generation.is_some() {
            self.appearance_refresh_queued = true;
            return Task::none();
        }
        let fingerprint = appearance_fingerprint_for_config_home(
            self.home.as_deref(),
            self.appearance_config_home.as_deref(),
        );
        if self.appearance_fingerprint.as_ref() == Some(&fingerprint) {
            return Task::none();
        }
        let generation = self.bump_appearance_generation();
        self.appearance_refresh_generation = Some(generation);
        self.appearance_refresh_fingerprint = Some((generation, fingerprint));
        self.appearance_refresh_queued = false;
        let home = self.home.clone();
        let config_home = self.appearance_config_home.clone();
        let fallback = Message::SystemAppearanceLoaded {
            generation,
            appearance: Box::new(self.system_appearance.clone()),
        };
        self.spawn_job(
            move || {
                let appearance =
                    system_appearance_for_config_home(home.as_deref(), config_home.as_deref());
                Message::SystemAppearanceLoaded {
                    generation,
                    appearance: Box::new(appearance),
                }
            },
            fallback,
        )
    }

    fn handle_system_appearance_loaded(
        &mut self,
        generation: u64,
        appearance: Gtk4Appearance,
    ) -> Task<Message> {
        if self.appearance_refresh_generation == Some(generation) {
            self.appearance_refresh_generation = None;
        }
        if generation != self.appearance_generation {
            return Task::none();
        }
        if let Some((pending_generation, _)) = &self.appearance_refresh_fingerprint
            && *pending_generation == generation
            && let Some((_, fingerprint)) = self.appearance_refresh_fingerprint.take()
        {
            self.appearance_fingerprint = Some(fingerprint);
        }
        let apply_task = if appearance == self.system_appearance {
            Task::none()
        } else {
            self.apply_system_appearance(appearance)
        };
        let follow_up = if self.appearance_refresh_queued {
            self.appearance_refresh_queued = false;
            self.request_system_appearance_refresh()
        } else {
            Task::none()
        };
        Task::batch([apply_task, follow_up])
    }

    fn apply_system_appearance(&mut self, appearance: Gtk4Appearance) -> Task<Message> {
        self.appearance_apply_count = self.appearance_apply_count.wrapping_add(1);
        self.resolved_theme = theme::theme_for_appearance(&appearance);
        self.system_appearance = appearance;
        Task::none()
    }

    fn request_theming_refresh(
        &mut self,
        reset_window_buttons: bool,
        preserve_error: bool,
    ) -> Task<Message> {
        self.theming_data_generation = self.theming_data_generation.wrapping_add(1);
        self.theming.refresh_pending = true;
        self.invalidate_focus_refresh();
        let appearance_generation = self.bump_appearance_generation();
        let generation = self.theming_data_generation;
        let window_buttons_edit_generation = self.theming.window_buttons_edit_generation;
        let home = self.home.clone();
        let config = self.component_path(Component::Ashell);
        let config_home = self.appearance_config_home.clone();
        let fallback_window_buttons = self.theming.window_buttons_baseline;
        let fallback_appearance = self.system_appearance.clone();
        let fallback = Message::ThemingDataLoaded {
            generation,
            appearance_generation,
            window_buttons_edit_generation,
            reset_window_buttons,
            preserve_error,
            data: Box::new(ThemingData {
                status: None,
                snapshot: None,
                error: Some("theming worker failed".to_owned()),
                appearance: fallback_appearance,
            }),
        };
        self.spawn_job(
            move || {
                let data = compute_theming_data(home, config, fallback_window_buttons, config_home);
                Message::ThemingDataLoaded {
                    generation,
                    appearance_generation,
                    window_buttons_edit_generation,
                    reset_window_buttons,
                    preserve_error,
                    data: Box::new(data),
                }
            },
            fallback,
        )
    }

    fn request_theming_refresh_for_selection(&mut self) -> Task<Message> {
        if matches!(self.operation_runtime, OperationRuntime::TestManual { .. }) {
            self.refresh_theming_data()
        } else {
            self.request_theming_refresh(false, false)
        }
    }

    fn apply_theming_data(
        &mut self,
        data: ThemingData,
        reset_window_buttons: bool,
        preserve_error: bool,
        window_buttons_edit_generation: u64,
        apply_appearance: bool,
    ) -> Task<Message> {
        self.theming.status = None;
        self.theming.snapshot = None;
        if !preserve_error {
            self.theming.error = None;
        }
        let ThemingData {
            status,
            snapshot,
            error,
            appearance,
        } = data;
        let Some(status) = status else {
            if let Some(error) = error {
                self.theming.error = Some(error);
            }
            return if apply_appearance {
                self.apply_system_appearance(appearance)
            } else {
                Task::none()
            };
        };
        let was_dirty = self.theming.window_buttons != self.theming.window_buttons_baseline;
        let has_newer_edit =
            window_buttons_edit_generation != self.theming.window_buttons_edit_generation;
        let baseline = status.window_buttons();
        self.theming.window_buttons_baseline = baseline;
        if !has_newer_edit && (reset_window_buttons || !was_dirty) {
            self.theming.window_buttons = baseline;
        }
        self.theming.status = Some(status);
        self.theming.snapshot = snapshot;
        if let Some(error) = error {
            self.theming.error = Some(error);
        }
        if apply_appearance {
            self.apply_system_appearance(appearance)
        } else {
            Task::none()
        }
    }

    fn handle_theming_data_loaded(
        &mut self,
        generation: u64,
        appearance_generation: u64,
        window_buttons_edit_generation: u64,
        reset_window_buttons: bool,
        preserve_error: bool,
        data: ThemingData,
    ) -> Task<Message> {
        if generation != self.theming_data_generation {
            return Task::none();
        }
        self.theming.refresh_pending = false;
        let apply_appearance = appearance_generation == self.appearance_generation;
        self.apply_theming_data(
            data,
            reset_window_buttons,
            preserve_error,
            window_buttons_edit_generation,
            apply_appearance,
        )
    }

    fn request_theming_apply(&mut self) -> Task<Message> {
        if self.theming.pending_apply.is_some() {
            return Task::none();
        }
        if self.theming.refresh_pending {
            self.theming.error = Some(
                "Theming refresh is still running. Wait for it to finish before applying."
                    .to_owned(),
            );
            return Task::none();
        }
        if self.is_pending_operation(Component::Ashell) {
            self.theming.error =
                Some("Theming apply is blocked while an Ashell apply is running.".to_owned());
            return Task::none();
        }
        if !self.theming_available() {
            self.theming.error = Some("Theming is disabled or unavailable.".to_owned());
            return Task::none();
        }
        if !self
            .theming
            .status
            .as_ref()
            .is_some_and(|status| status.available)
        {
            return Task::none();
        }
        self.open_confirm(ConfirmKind::ApplyTheming)
    }

    fn start_theming_apply(&mut self) -> Task<Message> {
        if self.theming.pending_apply.is_some() || self.is_pending_operation(Component::Ashell) {
            self.theming.error =
                Some("Theming apply is blocked while an Ashell apply is running.".to_owned());
            return Task::none();
        }
        if self.theming.refresh_pending {
            self.theming.error = Some(
                "Theming refresh is still running. Wait for it to finish before applying."
                    .to_owned(),
            );
            return Task::none();
        }
        if !self.theming_available() {
            self.theming.error = Some("Theming is disabled or unavailable.".to_owned());
            return Task::none();
        }
        if !self
            .theming
            .status
            .as_ref()
            .is_some_and(|status| status.available)
        {
            self.theming.error = Some(self.tr("theming-inactive", &[]));
            return Task::none();
        }
        let Some(home) = self.home.clone() else {
            self.theming.error = Some(self.tr("theming-home-missing", &[]));
            return Task::none();
        };
        let config = match self.component_path(Component::Ashell) {
            Ok(path) => path,
            Err(error) => {
                self.theming.error = Some(error);
                return Task::none();
            }
        };
        let id = self.allocate_operation_id();
        self.invalidate_focus_refresh();
        let _ = self.bump_appearance_generation();
        self.theming.pending_apply = Some(id);
        self.theming.report = None;
        self.theming.notice = None;
        self.theming.error = None;
        let buttons = self.theming.window_buttons;
        let worker_error = self.tr("theming-worker-failed", &[]);
        let config_home = self.appearance_config_home.clone();
        let fallback = Message::ThemingApplyFinished {
            id,
            result: Err(worker_error),
        };
        self.spawn_job(
            move || {
                let result =
                    apply_theming_with_config_home(&home, &config, buttons, config_home.as_deref())
                        .map_err(|error| error.to_string());
                Message::ThemingApplyFinished { id, result }
            },
            fallback,
        )
    }

    fn handle_theming_apply_finished(
        &mut self,
        id: u64,
        result: Result<ThemeApplyReport, String>,
    ) -> Task<Message> {
        if self.theming.pending_apply != Some(id) {
            return Task::none();
        }
        self.theming.pending_apply = None;
        match result {
            Ok(report) => {
                let failed = report
                    .results
                    .iter()
                    .filter(|result| result.outcome == ThemingOutcome::Failed)
                    .count();
                let refresh = self.request_theming_refresh(failed == 0, true);
                if failed == 0 {
                    self.theming.error = None;
                    self.theming.notice = Some(self.tr("theming-apply-success", &[]));
                } else {
                    let message = self.tr(
                        "theming-apply-partial",
                        &[("count", failed.to_string().as_str())],
                    );
                    self.theming.error = Some(message);
                    self.theming.notice = None;
                }
                self.theming.report = Some(report);
                refresh
            }
            Err(error) => {
                let refresh = self.request_theming_refresh(false, true);
                let message = self.tr("theming-apply-failed", &[("error", error.as_str())]);
                self.theming.report = None;
                self.theming.notice = None;
                self.theming.error = Some(message);
                refresh
            }
        }
    }

    fn load_editor(&self, component: Component) -> EditorState {
        let (bytes, read_error) = match self.component_path(component) {
            Ok(path) => match guard::read(&path) {
                Ok(bytes) => (bytes, None),
                Err(error) => (Vec::new(), Some(error.to_string())),
            },
            Err(error) => (Vec::new(), Some(error)),
        };
        EditorState {
            read_error,
            ..EditorState::new(bytes)
        }
    }

    fn component_path(&self, component: Component) -> Result<PathBuf, String> {
        let paths = self.paths.as_ref().map_err(ToString::to_string)?;
        Ok(match component {
            Component::Ashell => paths.ashell.clone(),
            Component::Niri => paths.niri.clone(),
            Component::Greetd => paths.greetd.clone(),
            Component::Regreet => paths.regreet.clone(),
            Component::Veila => paths.veila.clone(),
            Component::Stasis => paths.stasis.clone(),
            Component::Raffi => paths.raffi.clone(),
            Component::LogNotify => paths.log_notify.clone(),
            Component::Awww | Component::AwwwSession => {
                return Err(self.tr("awww-no-config", &[]));
            }
        })
    }

    fn flush_component_draft(&mut self, component: Component) {
        if !self.draft_render_pending.contains(&component) {
            return;
        }
        match component {
            Component::Ashell => self.flush_ashell_draft(false),
            Component::Niri => self.flush_niri_draft(false),
            Component::Greetd => self.flush_greetd_draft(false),
            Component::Regreet => self.flush_regreet_draft(false),
            Component::Veila => self.flush_veila_draft(false),
            Component::Stasis => self.flush_stasis_draft(false),
            Component::Raffi => self.flush_raffi_draft(false),
            Component::LogNotify => self.flush_log_notify_draft(false),
            Component::Awww | Component::AwwwSession => {
                self.draft_render_pending.remove(&component);
            }
        }
    }

    fn mark_draft_render_pending(&mut self, component: Component) {
        self.draft_render_pending.insert(component);
        self.draft_edit_generation = self.draft_edit_generation.wrapping_add(1);
    }

    fn flush_all_pending_drafts(&mut self) {
        let pending: Vec<Component> = self.draft_render_pending.iter().copied().collect();
        for component in pending {
            self.flush_component_draft(component);
        }
    }

    fn allocate_operation_id(&mut self) -> u64 {
        let id = self.next_operation_id;
        self.next_operation_id = self.next_operation_id.saturating_add(1);
        id
    }

    fn spawn_job(
        &mut self,
        job: impl FnOnce() -> Message + Send + 'static,
        fallback: Message,
    ) -> Task<Message> {
        let job: OperationJob = Box::new(job);
        if matches!(self.operation_runtime, OperationRuntime::TestInline) {
            let message =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).unwrap_or(fallback);
            let _ = self.update(message);
            return Task::none();
        }
        match &mut self.operation_runtime {
            OperationRuntime::Iced => {
                let (sender, receiver) = iced::futures::channel::oneshot::channel();
                let thread_fallback = fallback.clone();
                let receiver_fallback = fallback.clone();
                let spawned = std::thread::Builder::new()
                    .name("desktop-settings-worker".to_owned())
                    .spawn(move || {
                        let message = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                            .unwrap_or(thread_fallback);
                        let _ = sender.send(message);
                    });
                if spawned.is_err() {
                    return Task::done(fallback);
                }
                Task::perform(
                    async move { receiver.await.unwrap_or(receiver_fallback) },
                    |message| message,
                )
            }
            OperationRuntime::TestManual { jobs } => {
                jobs.push_back(QueuedOperation { job, fallback });
                Task::none()
            }
            OperationRuntime::TestThreaded { receivers } => {
                let (sender, receiver) = mpsc::channel();
                let worker_sender = sender.clone();
                let thread_fallback = fallback.clone();
                let spawned = std::thread::Builder::new()
                    .name("desktop-settings-test-worker".to_owned())
                    .spawn(move || {
                        let message = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                            .unwrap_or(thread_fallback);
                        let _ = worker_sender.send(message);
                    });
                if spawned.is_err() {
                    let _ = sender.send(fallback);
                }
                receivers.push_back(receiver);
                Task::none()
            }
            OperationRuntime::TestInline => Task::none(),
        }
    }

    fn set_validation(&mut self, component: Component, result: Result<ValidationReport, String>) {
        let state = ValidationState { component, result };
        self.validations.insert(component, state.clone());
        self.validation = Some(state);
    }

    fn clear_validation(&mut self, component: Component) {
        self.validations.remove(&component);
        if self
            .validation
            .as_ref()
            .is_some_and(|state| state.component == component)
        {
            self.validation = None;
        }
    }

    fn clear_all_validations(&mut self) {
        self.validations.clear();
        self.validation = None;
    }

    fn validation_for(&self, component: Component) -> Option<&ValidationState> {
        self.validations.get(&component)
    }

    fn validation_failure_text(&self, failure: ValidationFailure) -> String {
        match failure {
            ValidationFailure::MissingBinary(binary) => {
                self.tr("validate-not-found", &[("binary", binary)])
            }
            ValidationFailure::Message(error) => error,
        }
    }

    fn validation_cache_candidate(
        &self,
        component: Component,
        draft: &[u8],
    ) -> Option<ValidationCacheCandidate> {
        let entry = self.validation_cache.get(&component)?;
        if entry.component != component
            || entry.draft.as_slice() != draft
            || entry.detection != self.detection
        {
            return None;
        }
        let validator = validator_identity(component, &self.detection);
        if entry.validator != validator {
            return None;
        }
        Some(ValidationCacheCandidate {
            validator: entry.validator.clone(),
            dependencies: entry.dependencies,
            report: entry.report.clone(),
        })
    }

    /// Number of dependency probes during cache lookups, exposed for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn validation_dependency_reads_for_test(&self) -> u64 {
        self.validation_dependency_reads
    }

    fn store_validation_result(
        &mut self,
        component: Component,
        draft: &[u8],
        detection: &Detection,
        fingerprint: ValidationFingerprint,
        report: &ValidationReport,
    ) {
        if !fingerprint.dependencies_complete {
            return;
        }
        self.validation_cache.insert(
            component,
            ValidationCacheEntry {
                component,
                draft: draft.to_vec(),
                detection: detection.clone(),
                validator: fingerprint.validator,
                dependencies: fingerprint.dependencies,
                report: report.clone(),
            },
        );
    }

    fn editor_draft_matches(&self, component: Component, draft: &[u8]) -> bool {
        self.editors
            .get(&component)
            .is_some_and(|editor| editor.draft.as_slice() == draft)
    }

    fn validate_current(&mut self) -> Task<Message> {
        let Some(component) = self.section.component() else {
            return Task::none();
        };
        self.flush_component_draft(component);
        if self.is_pending_operation(component) {
            return Task::none();
        }
        self.ensure_editor(component);
        if let Some(error) = self
            .editors
            .get(&component)
            .and_then(|editor| editor.read_error.clone())
        {
            self.set_validation(component, Err(error));
            return Task::none();
        }
        if let Some(error) = self.form_error(component).map(str::to_owned) {
            self.set_validation(component, Err(error));
            return Task::none();
        }
        let draft = self
            .editors
            .get(&component)
            .map_or_else(Vec::new, |editor| editor.draft.clone());
        let cached = self.validation_cache_candidate(component, &draft);
        let detection = self.detection.clone();
        let config_path = self.component_path(component).ok();
        self.start_validation_job(
            component,
            draft,
            detection,
            config_path,
            cached,
            ValidationPurpose::Validate,
        )
    }

    fn start_validation_job(
        &mut self,
        component: Component,
        draft: Vec<u8>,
        detection: Detection,
        config_path: Option<PathBuf>,
        cached: Option<ValidationCacheCandidate>,
        purpose: ValidationPurpose,
    ) -> Task<Message> {
        let id = self.allocate_operation_id();
        self.validation_cache.remove(&component);
        if cached.is_some() {
            self.validation_dependency_reads = self.validation_dependency_reads.wrapping_add(1);
        }
        self.pending_operations.insert(
            component,
            PendingOperation {
                id,
                phase: PendingPhase::Validating,
            },
        );
        let draft_job = draft.clone();
        let draft_fallback = draft.clone();
        let detection_job = detection.clone();
        let detection_fallback = detection.clone();
        let config_path_job = config_path.clone();
        let cached_job = cached;
        let purpose_job = purpose.clone();
        let purpose_fallback = purpose;
        let fallback = Message::ValidationFinished {
            id,
            component,
            draft: draft_fallback,
            detection: Box::new(detection_fallback),
            purpose: purpose_fallback,
            fingerprint: ValidationFingerprint::default(),
            fingerprint_stable: false,
            result: Err(ValidationFailure::Message(
                "validation worker failed".to_owned(),
            )),
        };
        self.spawn_job(
            move || {
                let fingerprint_before = validation_fingerprint(
                    component,
                    &draft_job,
                    config_path_job.as_deref(),
                    &detection_job,
                );
                let cached_report = cached_job.and_then(|candidate| {
                    (candidate.validator == fingerprint_before.validator
                        && fingerprint_before.dependencies_complete
                        && candidate.dependencies == fingerprint_before.dependencies)
                        .then_some(candidate.report)
                });
                let (result, fingerprint_stable) = match cached_report {
                    Some(report) => (Ok(report), true),
                    None => {
                        let result = run_validation_job(
                            component,
                            &draft_job,
                            &detection_job,
                            config_path_job.as_deref(),
                        );
                        let fingerprint_after = validation_fingerprint(
                            component,
                            &draft_job,
                            config_path_job.as_deref(),
                            &detection_job,
                        );
                        let fingerprint_stable = fingerprint_before == fingerprint_after
                            && fingerprint_before.dependencies_complete;
                        (result, fingerprint_stable)
                    }
                };
                Message::ValidationFinished {
                    id,
                    component,
                    draft: draft_job,
                    detection: Box::new(detection_job),
                    purpose: purpose_job,
                    fingerprint: fingerprint_before,
                    fingerprint_stable,
                    result,
                }
            },
            fallback,
        )
    }

    fn spawn_apply_job(
        &mut self,
        id: u64,
        component: Component,
        draft: Vec<u8>,
        report: ValidationReport,
        context: ApplyContext,
    ) -> Task<Message> {
        let privileged = match component {
            Component::Greetd => Some(PrivilegedComponent::Greetd),
            Component::Regreet => Some(PrivilegedComponent::Regreet),
            _ => None,
        };
        let path = context.path.clone();
        let original = context.original.clone();
        let overwrite = context.overwrite;
        let draft_job = draft.clone();
        let draft_fallback = draft.clone();
        let report_job = report.clone();
        let report_fallback = report.clone();
        let context_fallback = context.clone();
        let fallback = Message::ApplyFinished {
            id,
            component,
            draft: draft_fallback,
            report: report_fallback,
            context: context_fallback,
            result: ApplyJobResult::Failed("apply worker failed".to_owned()),
        };
        self.spawn_job(
            move || {
                let result = run_apply_job(
                    &path,
                    &original,
                    &draft_job,
                    overwrite,
                    &report_job,
                    privileged,
                );
                Message::ApplyFinished {
                    id,
                    component,
                    draft: draft_job,
                    report: report_job,
                    context,
                    result,
                }
            },
            fallback,
        )
    }

    fn begin_awww_runtime(
        &mut self,
        id: u64,
        component: Component,
        persisted: bool,
        awww: PathBuf,
        image: PathBuf,
        resize: ResizeMode,
    ) -> Task<Message> {
        if !self.component_available(Component::Awww) {
            self.awww_notice = None;
            self.awww_error = Some(self.tr("awww-not-found", &[]));
            return Task::none();
        }
        self.pending_operations.insert(
            component,
            PendingOperation {
                id,
                phase: PendingPhase::Runtime,
            },
        );
        let job_awww = awww;
        let job_image = image;
        let job_resize = resize;
        let timeout = self.awww_timeout;
        let fallback = Message::AwwwRuntimeFinished {
            id,
            component,
            persisted,
            result: Err("wallpaper worker failed".to_owned()),
        };
        self.spawn_job(
            move || {
                let result =
                    wallpaper::set_with_timeout(&job_awww, &job_image, job_resize, timeout);
                Message::AwwwRuntimeFinished {
                    id,
                    component,
                    persisted,
                    result,
                }
            },
            fallback,
        )
    }

    fn handle_validation_finished(
        &mut self,
        id: u64,
        component: Component,
        draft: Vec<u8>,
        detection: Detection,
        purpose: ValidationPurpose,
        completion: ValidationCompletion,
    ) -> Task<Message> {
        let ValidationCompletion {
            result,
            fingerprint,
            fingerprint_stable,
        } = completion;
        let Some(pending) = self.pending_operations.get(&component) else {
            return Task::none();
        };
        if pending.id != id || pending.phase != PendingPhase::Validating {
            return Task::none();
        }
        self.flush_component_draft(component);
        let form_error = self.form_error(component).map(str::to_owned);
        let detection_matches = detection == self.detection;
        match purpose {
            ValidationPurpose::Validate => {
                self.pending_operations.remove(&component);
                let draft_matches =
                    detection_matches && self.editor_draft_matches(component, &draft);
                let current_matches = draft_matches && form_error.is_none();
                match result {
                    Ok(report) => {
                        if form_error.is_none()
                            && fingerprint_stable
                            && fingerprint.dependencies_complete
                        {
                            self.store_validation_result(
                                component,
                                &draft,
                                &detection,
                                fingerprint,
                                &report,
                            );
                        }
                        if let Some(error) = form_error {
                            self.set_validation(component, Err(error));
                        } else if current_matches {
                            self.set_validation(component, Ok(report));
                        }
                    }
                    Err(failure) => {
                        let error = self.validation_failure_text(failure);
                        if let Some(form_error) = form_error {
                            self.set_validation(component, Err(form_error));
                        } else if current_matches {
                            self.set_validation(component, Err(error));
                        }
                    }
                }
                Task::none()
            }
            ValidationPurpose::Apply(context) => {
                if !detection_matches {
                    self.pending_operations.remove(&component);
                    self.restore_request_after_abandon(component, context.request, None);
                    return Task::none();
                }
                let draft_matches = self.editor_draft_matches(component, &draft);
                match result {
                    Ok(report) => {
                        if fingerprint_stable
                            && fingerprint.dependencies_complete
                            && form_error.is_none()
                        {
                            self.store_validation_result(
                                component,
                                &draft,
                                &detection,
                                fingerprint,
                                &report,
                            );
                        }
                        if !draft_matches {
                            self.pending_operations.remove(&component);
                            self.restore_request_after_abandon(component, context.request, None);
                            return Task::none();
                        }
                        if !report.is_valid() {
                            self.pending_operations.remove(&component);
                            self.set_validation(component, Ok(report));
                            let message = self.validation_error(component);
                            self.handle_apply_request_failure(component, context.request, message);
                            return Task::none();
                        }
                        if let Some(error) = form_error {
                            self.pending_operations.remove(&component);
                            self.set_validation(component, Err(error.clone()));
                            self.restore_request_after_abandon(
                                component,
                                context.request,
                                Some(error),
                            );
                            return Task::none();
                        }
                        if let Some(pending) = self.pending_operations.get_mut(&component) {
                            pending.phase = PendingPhase::Applying;
                        }
                        self.spawn_apply_job(id, component, draft, report, context)
                    }
                    Err(failure) => {
                        self.pending_operations.remove(&component);
                        if !draft_matches {
                            self.restore_request_after_abandon(component, context.request, None);
                            return Task::none();
                        }
                        let error = self.validation_failure_text(failure);
                        self.set_validation(component, Err(error.clone()));
                        self.handle_apply_request_failure(component, context.request, Some(error));
                        Task::none()
                    }
                }
            }
        }
    }

    fn handle_apply_finished(
        &mut self,
        id: u64,
        component: Component,
        draft: Vec<u8>,
        report: ValidationReport,
        context: ApplyContext,
        result: ApplyJobResult,
    ) -> Task<Message> {
        let Some(pending) = self.pending_operations.get(&component) else {
            return Task::none();
        };
        if pending.id != id || pending.phase != PendingPhase::Applying {
            return Task::none();
        }
        self.pending_operations.remove(&component);
        match result {
            ApplyJobResult::Applied(outcome) => {
                self.finish_apply(component, draft, report, outcome);
                let refresh = if component == Component::Ashell {
                    self.request_theming_refresh(false, false)
                } else {
                    Task::none()
                };
                let follow = match context.request {
                    ApplyRequest::AwwwApply {
                        awww,
                        image,
                        resize,
                    }
                    | ApplyRequest::AwwwConfirm {
                        awww,
                        image,
                        resize,
                    } => {
                        self.clear_pending_awww();
                        self.begin_awww_runtime(id, component, true, awww, image, resize)
                    }
                    ApplyRequest::AwwwRemove => {
                        self.clear_pending_awww();
                        self.awww_notice = Some(self.tr("awww-removed", &[]));
                        Task::none()
                    }
                    ApplyRequest::RaffiAddon { .. }
                    | ApplyRequest::User
                    | ApplyRequest::Overwrite => Task::none(),
                };
                Task::batch([refresh, follow])
            }
            ApplyJobResult::ExternalChange => {
                match context.request {
                    ApplyRequest::AwwwApply {
                        awww,
                        image,
                        resize,
                    }
                    | ApplyRequest::AwwwConfirm {
                        awww,
                        image,
                        resize,
                    } => {
                        self.pending_awww = Some(PendingAwww::Apply {
                            awww,
                            image,
                            resize,
                        });
                    }
                    ApplyRequest::AwwwRemove => {
                        self.pending_awww = Some(PendingAwww::Remove);
                    }
                    ApplyRequest::RaffiAddon { .. }
                    | ApplyRequest::User
                    | ApplyRequest::Overwrite => {
                        if component == Component::Niri {
                            self.clear_pending_awww();
                        }
                    }
                }
                self.open_confirm(ConfirmKind::Overwrite(component))
            }
            ApplyJobResult::Failed(error) => {
                self.set_validation(component, Err(error.clone()));
                self.handle_apply_request_failure(component, context.request, Some(error));
                Task::none()
            }
        }
    }

    fn handle_awww_runtime_finished(
        &mut self,
        id: u64,
        component: Component,
        persisted: bool,
        result: Result<(), String>,
    ) -> Task<Message> {
        if self
            .pending_operations
            .get(&component)
            .is_some_and(|pending| pending.id == id && pending.phase == PendingPhase::Runtime)
        {
            self.pending_operations.remove(&component);
        }
        match result {
            Ok(()) => {
                self.awww_error = None;
                self.awww_notice = Some(if persisted {
                    self.tr("awww-applied", &[])
                } else {
                    self.tr("awww-applied-runtime", &[])
                });
            }
            Err(error) => {
                self.awww_notice = None;
                self.awww_error = Some(if persisted {
                    self.tr("awww-runtime-failed", &[("error", error.as_str())])
                } else {
                    error
                });
            }
        }
        Task::none()
    }

    fn handle_apply_request_failure(
        &mut self,
        component: Component,
        request: ApplyRequest,
        message: Option<String>,
    ) {
        self.flush_component_draft(component);
        match request {
            ApplyRequest::RaffiAddon {
                draft,
                toggled,
                dirty,
                notice,
            } => {
                let current_matches = self.editor_draft_matches(component, &toggled);
                if current_matches {
                    if let Some(editor) = self.editors.get_mut(&component) {
                        editor.draft = draft;
                        editor.dirty = dirty;
                        editor.notice = notice;
                    }
                    self.rebuild_raffi_form();
                }
                let error = message.unwrap_or_else(|| self.tr("raffi-addon-failed", &[]));
                self.set_raffi_error(&error);
            }
            ApplyRequest::AwwwApply { .. }
            | ApplyRequest::AwwwRemove
            | ApplyRequest::AwwwConfirm { .. } => {
                self.clear_pending_awww();
                self.awww_notice = None;
                let error = message.unwrap_or_else(|| self.tr("awww-persist-failed", &[]));
                self.awww_error = Some(error);
            }
            ApplyRequest::User | ApplyRequest::Overwrite => {}
        }
    }

    fn restore_request_after_abandon(
        &mut self,
        component: Component,
        request: ApplyRequest,
        message: Option<String>,
    ) {
        match request {
            ApplyRequest::RaffiAddon { .. } => {
                self.handle_apply_request_failure(component, request, message);
            }
            ApplyRequest::AwwwApply { .. }
            | ApplyRequest::AwwwRemove
            | ApplyRequest::AwwwConfirm { .. } => {
                let message = message.or_else(|| Some(self.tr("awww-superseded", &[])));
                self.handle_apply_request_failure(component, request, message);
            }
            ApplyRequest::User | ApplyRequest::Overwrite => {}
        }
    }

    fn handle_apply_request_unchanged(
        &mut self,
        component: Component,
        request: ApplyRequest,
    ) -> Task<Message> {
        match request {
            ApplyRequest::AwwwApply {
                awww,
                image,
                resize,
            } => {
                let id = self.allocate_operation_id();
                self.begin_awww_runtime(id, component, true, awww, image, resize)
            }
            ApplyRequest::AwwwRemove => {
                self.awww_notice = Some(self.tr("awww-removed", &[]));
                Task::none()
            }
            ApplyRequest::RaffiAddon { .. }
            | ApplyRequest::AwwwConfirm { .. }
            | ApplyRequest::User
            | ApplyRequest::Overwrite => Task::none(),
        }
    }

    fn apply_component(&mut self, component: Component, overwrite: bool) -> Task<Message> {
        let request = if overwrite {
            ApplyRequest::Overwrite
        } else {
            ApplyRequest::User
        };
        self.start_apply(component, overwrite, request)
    }

    fn start_apply(
        &mut self,
        component: Component,
        overwrite: bool,
        request: ApplyRequest,
    ) -> Task<Message> {
        self.flush_component_draft(component);
        if component == Component::Niri && !request.requires_apply() {
            self.clear_pending_awww();
        }
        if self.is_pending_operation(component) {
            self.restore_request_after_abandon(component, request, None);
            return Task::none();
        }
        let request_component_available = self.component_available(component)
            && match &request {
                ApplyRequest::AwwwApply { .. }
                | ApplyRequest::AwwwRemove
                | ApplyRequest::AwwwConfirm { .. } => self.component_available(Component::Awww),
                ApplyRequest::RaffiAddon { .. } | ApplyRequest::User | ApplyRequest::Overwrite => {
                    true
                }
            };
        if !request_component_available {
            let error = "Component is disabled or unavailable.".to_owned();
            self.set_validation(component, Err(error.clone()));
            self.handle_apply_request_failure(component, request, Some(error));
            return Task::none();
        }
        if component == Component::Ashell && self.theming.pending_apply.is_some() {
            let error = "Ashell apply is blocked while theming apply is running.".to_owned();
            self.set_validation(component, Err(error.clone()));
            self.handle_apply_request_failure(component, request, Some(error));
            return Task::none();
        }
        self.ensure_editor(component);
        if let Some(error) = self
            .editors
            .get(&component)
            .and_then(|editor| editor.read_error.clone())
        {
            self.set_validation(component, Err(error.clone()));
            self.handle_apply_request_failure(component, request, Some(error));
            return Task::none();
        }
        if let Some(error) = self.form_error(component).map(str::to_owned) {
            self.handle_apply_request_failure(component, request, Some(error));
            return Task::none();
        }
        let Some(editor) = self.editors.get(&component) else {
            self.handle_apply_request_failure(component, request, None);
            return Task::none();
        };
        if !editor.dirty && !overwrite && !request.requires_apply() {
            return self.handle_apply_request_unchanged(component, request);
        }
        let path = match self.component_path(component) {
            Ok(path) => path,
            Err(error) => {
                self.set_validation(component, Err(error.clone()));
                self.handle_apply_request_failure(component, request, Some(error));
                return Task::none();
            }
        };
        let original = editor.original.clone();
        let draft = editor.draft.clone();
        let cached = self.validation_cache_candidate(component, &draft);
        let config_path = Some(path.clone());
        let context = ApplyContext {
            path,
            original,
            overwrite,
            request,
        };
        let detection = self.detection.clone();
        self.start_validation_job(
            component,
            draft,
            detection,
            config_path,
            cached,
            ValidationPurpose::Apply(context),
        )
    }

    fn validation_error(&self, component: Component) -> Option<String> {
        let state = self.validation_for(component)?;
        match &state.result {
            Ok(report) if !report.is_valid() => {
                let details = if report.stderr.trim().is_empty() {
                    report.stdout.trim()
                } else {
                    report.stderr.trim()
                };
                Some(if details.is_empty() {
                    report.exit_code.map_or_else(
                        || "validation failed".to_owned(),
                        |code| format!("validation failed with exit code {code}"),
                    )
                } else {
                    details.to_owned()
                })
            }
            Err(error) => Some(error.clone()),
            _ => None,
        }
    }

    fn finish_apply(
        &mut self,
        component: Component,
        draft: Vec<u8>,
        report: ValidationReport,
        outcome: ApplyOutcome,
    ) -> bool {
        self.flush_component_draft(component);
        let current_matches =
            self.editor_draft_matches(component, &draft) && self.form_error(component).is_none();
        let success = outcome.backup.as_ref().map_or_else(
            || self.tr("apply-success", &[]),
            |backup| {
                self.tr(
                    "apply-success-backup",
                    &[("path", &backup.display().to_string())],
                )
            },
        );
        let note = self.tr("apply-success-note", &[]);
        if let Some(editor) = self.editors.get_mut(&component) {
            editor.original = draft;
            if current_matches {
                editor.draft = editor.original.clone();
                editor.dirty = false;
            } else {
                editor.dirty = true;
            }
            editor.read_error = None;
            editor.notice = Some(format!("{success} {note}"));
        }
        if current_matches {
            self.set_validation(component, Ok(report));
            self.rebuild_component_form(component);
        }
        current_matches
    }

    fn rebuild_component_form(&mut self, component: Component) {
        match component {
            Component::Ashell => self.rebuild_ashell_form(),
            Component::Niri => self.rebuild_niri_form(),
            Component::Greetd => self.rebuild_greetd_form(),
            Component::Regreet => self.rebuild_regreet_form(),
            Component::Veila => self.rebuild_veila_form(),
            Component::Stasis => self.rebuild_stasis_form(),
            Component::Raffi => self.rebuild_raffi_form(),
            Component::LogNotify => self.rebuild_log_notify_form(),
            Component::Awww | Component::AwwwSession => {}
        }
    }

    fn rebuild_ashell_form(&mut self) {
        self.draft_render_pending.remove(&Component::Ashell);
        let Some(editor) = self.editors.get(&Component::Ashell) else {
            self.ashell_form = None;
            return;
        };
        let source = String::from_utf8(editor.draft.clone());
        let form = match source {
            Ok(source) => match AshellConfig::parse(source) {
                Ok(baseline) => {
                    let values = baseline.values().clone();
                    let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
                    AshellForm {
                        baseline,
                        values,
                        render_cache,
                        error: None,
                        raw: BTreeMap::new(),
                        raw_dirty: BTreeSet::new(),
                        raw_error: false,
                    }
                }
                Err(error) => {
                    let baseline = AshellConfig::parse("").expect("empty config parses");
                    let values = AshellValues::default();
                    let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
                    AshellForm {
                        baseline,
                        values,
                        render_cache,
                        error: Some(error.to_string()),
                        raw: BTreeMap::new(),
                        raw_dirty: BTreeSet::new(),
                        raw_error: false,
                    }
                }
            },
            Err(error) => {
                let baseline = AshellConfig::parse("").expect("empty config parses");
                let values = AshellValues::default();
                let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
                AshellForm {
                    baseline,
                    values,
                    render_cache,
                    error: Some(error.to_string()),
                    raw: BTreeMap::new(),
                    raw_dirty: BTreeSet::new(),
                    raw_error: false,
                }
            }
        };
        self.ashell_form = Some(form);
        *self.form_cache_builds.entry(Component::Ashell).or_default() += 1;
        self.custom_module_generation = self.custom_module_generation.wrapping_add(1);
    }

    fn rebuild_niri_form(&mut self) {
        self.draft_render_pending.remove(&Component::Niri);
        let Some(editor) = self.editors.get(&Component::Niri) else {
            self.niri_form = None;
            return;
        };
        let source = String::from_utf8(editor.draft.clone());
        let form = match source {
            Ok(source) => match NiriConfig::parse(source) {
                Ok(baseline) => {
                    let values = baseline.values().clone();
                    NiriForm::new(baseline, values, None)
                }
                Err(error) => NiriForm::new(
                    NiriConfig::parse("").expect("empty config parses"),
                    NiriValues::default(),
                    Some(error.to_string()),
                ),
            },
            Err(error) => NiriForm::new(
                NiriConfig::parse("").expect("empty config parses"),
                NiriValues::default(),
                Some(error.to_string()),
            ),
        };
        self.niri_form = Some(form);
    }

    fn update_niri_text(&mut self, field: NiriField, value: &str) {
        if field.options().is_some() {
            self.apply_niri_text_now(field, value);
            return;
        }
        if let Some(form) = &mut self.niri_form {
            let key = niri_raw_key(field);
            form.raw_main.insert(key.clone(), (field, value.to_owned()));
            form.raw_dirty_main.insert(key);
            self.mark_draft_render_pending(Component::Niri);
        }
    }

    fn apply_niri_text_now(&mut self, field: NiriField, value: &str) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let spring_kind = niri_spring_field_kind(field);
        let NiriForm { values, error, .. } = form;
        let string = || (!value.is_empty()).then(|| value.to_owned());
        match field {
            NiriField::LayoutGaps => {
                values.layout_gaps = parsed_value!(error, parse_optional_f64, value, "layout_gaps")
            }
            NiriField::BorderWidth => {
                values.layout_border_width =
                    parsed_value!(error, parse_optional_f64, value, "layout_border_width")
            }
            NiriField::FocusRingWidth => {
                values.layout_focus_ring_width =
                    parsed_value!(error, parse_optional_f64, value, "layout_focus_ring_width")
            }
            NiriField::StrutLeft => {
                values.layout_struts.left = parsed_value!(error, parse_optional_f64, value, "left")
            }
            NiriField::StrutRight => {
                values.layout_struts.right =
                    parsed_value!(error, parse_optional_f64, value, "right")
            }
            NiriField::StrutTop => {
                values.layout_struts.top = parsed_value!(error, parse_optional_f64, value, "top")
            }
            NiriField::StrutBottom => {
                values.layout_struts.bottom =
                    parsed_value!(error, parse_optional_f64, value, "bottom")
            }
            NiriField::AnimationsSlowdown => {
                values.animations_slowdown =
                    parsed_value!(error, parse_optional_f64, value, "animations_slowdown")
            }
            NiriField::WindowOpenMs => {
                values.animations_window_open_ms = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "animations_window_open_ms"
                )
            }
            NiriField::WindowOpenCurve => {
                values.animations_window_open_curve =
                    match parse_curve_field(value, "window-open.curve") {
                        Ok(curve) => curve,
                        Err(message) => {
                            *error = Some(message);
                            return;
                        }
                    };
            }
            NiriField::WindowCloseMs => {
                values.animations_window_close_ms = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "animations_window_close_ms"
                )
            }
            NiriField::WindowCloseCurve => {
                values.animations_window_close_curve =
                    match parse_curve_field(value, "window-close.curve") {
                        Ok(curve) => curve,
                        Err(message) => {
                            *error = Some(message);
                            return;
                        }
                    };
            }
            NiriField::WindowOpenSpringDampingRatio
            | NiriField::WindowOpenSpringStiffness
            | NiriField::WindowOpenSpringEpsilon => {
                let spring_field = match field {
                    NiriField::WindowOpenSpringDampingRatio => NiriAnimationField::DampingRatio,
                    NiriField::WindowOpenSpringStiffness => NiriAnimationField::Stiffness,
                    _ => NiriAnimationField::Epsilon,
                };
                if let Err(message) = update_spring_text(
                    &mut values.animations_window_open_ms,
                    &mut values.animations_window_open_curve,
                    &mut values.animations_window_open_spring,
                    spring_field,
                    value,
                    "window-open",
                ) {
                    *error = Some(message);
                    return;
                }
            }
            NiriField::WindowOpenCustomShader => {
                values.animations_window_open_custom_shader = string();
            }
            NiriField::WindowCloseSpringDampingRatio
            | NiriField::WindowCloseSpringStiffness
            | NiriField::WindowCloseSpringEpsilon => {
                let spring_field = match field {
                    NiriField::WindowCloseSpringDampingRatio => NiriAnimationField::DampingRatio,
                    NiriField::WindowCloseSpringStiffness => NiriAnimationField::Stiffness,
                    _ => NiriAnimationField::Epsilon,
                };
                if let Err(message) = update_spring_text(
                    &mut values.animations_window_close_ms,
                    &mut values.animations_window_close_curve,
                    &mut values.animations_window_close_spring,
                    spring_field,
                    value,
                    "window-close",
                ) {
                    *error = Some(message);
                    return;
                }
            }
            NiriField::WindowCloseCustomShader => {
                values.animations_window_close_custom_shader = string();
            }
            NiriField::KeyboardLayout => values.keyboard_layout = string(),
            NiriField::KeyboardRepeatDelay => {
                values.keyboard_repeat_delay =
                    parsed_value!(error, parse_optional_u32, value, "keyboard_repeat_delay")
            }
            NiriField::KeyboardRepeatRate => {
                values.keyboard_repeat_rate =
                    parsed_value!(error, parse_optional_u32, value, "keyboard_repeat_rate")
            }
            NiriField::KeyboardTrackLayout => values.keyboard_track_layout = string(),
            NiriField::TouchpadAccelSpeed => {
                values.touchpad_accel_speed =
                    parsed_value!(error, parse_optional_f64, value, "touchpad_accel_speed")
            }
            NiriField::TouchpadAccelProfile => values.touchpad_accel_profile = string(),
            NiriField::MouseAccelSpeed => {
                values.mouse_accel_speed =
                    parsed_value!(error, parse_optional_f64, value, "mouse_accel_speed")
            }
            NiriField::MouseAccelProfile => values.mouse_accel_profile = string(),
            NiriField::CursorSize => {
                values.cursor_size = parsed_value!(error, parse_optional_u32, value, "cursor_size")
            }
            NiriField::CursorTheme => values.cursor_theme = string(),
            NiriField::ScreenshotPath => values.screenshot_path = string(),
            NiriField::HotCorners => {
                values.gestures.hot_corners = value
                    .split(',')
                    .map(str::trim)
                    .filter(|corner| !corner.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            NiriField::EdgeViewWidth => {
                values.gestures.dnd_edge_view_scroll.trigger_width =
                    parsed_value!(error, parse_optional_f64, value, "trigger_width");
            }
            NiriField::EdgeViewHeight => {
                values.gestures.dnd_edge_view_scroll.trigger_height =
                    parsed_value!(error, parse_optional_f64, value, "trigger_height");
            }
            NiriField::EdgeViewDelay => {
                values.gestures.dnd_edge_view_scroll.delay_ms =
                    parsed_value!(error, parse_optional_u32, value, "delay_ms");
            }
            NiriField::EdgeViewSpeed => {
                values.gestures.dnd_edge_view_scroll.max_speed =
                    parsed_value!(error, parse_optional_f64, value, "max_speed");
            }
            NiriField::EdgeWorkspaceWidth => {
                values.gestures.dnd_edge_workspace_switch.trigger_width =
                    parsed_value!(error, parse_optional_f64, value, "trigger_width");
            }
            NiriField::EdgeWorkspaceHeight => {
                values.gestures.dnd_edge_workspace_switch.trigger_height =
                    parsed_value!(error, parse_optional_f64, value, "trigger_height");
            }
            NiriField::EdgeWorkspaceDelay => {
                values.gestures.dnd_edge_workspace_switch.delay_ms =
                    parsed_value!(error, parse_optional_u32, value, "delay_ms");
            }
            NiriField::OverviewZoom => {
                values.overview_zoom =
                    parsed_value!(error, parse_optional_f64, value, "overview_zoom")
            }
            NiriField::InputModKey => values.input_mod_key = string(),
            NiriField::InputModKeyNested => values.input_mod_key_nested = string(),
            NiriField::OverviewBackdropColor => values.overview_backdrop_color = string(),
            NiriField::OverviewShadowSoftness => {
                let parsed = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "overview.workspace-shadow.softness"
                );
                values
                    .overview_workspace_shadow
                    .get_or_insert_with(Default::default)
                    .softness = parsed;
            }
            NiriField::OverviewShadowSpread => {
                let parsed = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "overview.workspace-shadow.spread"
                );
                values
                    .overview_workspace_shadow
                    .get_or_insert_with(Default::default)
                    .spread = parsed;
            }
            NiriField::OverviewShadowColor => {
                values
                    .overview_workspace_shadow
                    .get_or_insert_with(Default::default)
                    .color = string();
            }
            NiriField::TrackpointAccelSpeed => {
                values.input_trackpoint.accel_speed =
                    parsed_value!(error, parse_optional_f64, value, "accel_speed");
            }
            NiriField::TrackpointAccelProfile => values.input_trackpoint.accel_profile = string(),
            NiriField::TrackpointScrollMethod => values.input_trackpoint.scroll_method = string(),
            NiriField::TrackpointScrollButton => {
                values.input_trackpoint.scroll_button =
                    parsed_value!(error, parse_optional_u32, value, "scroll_button");
            }
            NiriField::TrackballAccelSpeed => {
                values.input_trackball.accel_speed =
                    parsed_value!(error, parse_optional_f64, value, "accel_speed");
            }
            NiriField::TrackballAccelProfile => values.input_trackball.accel_profile = string(),
            NiriField::TrackballScrollMethod => values.input_trackball.scroll_method = string(),
            NiriField::TrackballScrollButton => {
                values.input_trackball.scroll_button =
                    parsed_value!(error, parse_optional_u32, value, "scroll_button");
            }
            NiriField::TabletMapOutput => values.input_tablet.map_to_output = string(),
            NiriField::TabletCalibration => {
                values.input_tablet.calibration_matrix = parsed_value!(
                    error,
                    parse_calibration_field,
                    value,
                    "input.tablet.calibration-matrix"
                );
            }
            NiriField::TouchMapOutput => values.input_touch.map_to_output = string(),
            NiriField::TouchCalibration => {
                values.input_touch.calibration_matrix = parsed_value!(
                    error,
                    parse_calibration_field,
                    value,
                    "input.touch.calibration-matrix"
                );
            }
            NiriField::XwaylandPath => values.xwayland_satellite_path = string(),
            NiriField::EdgeWorkspaceSpeed => {
                values.gestures.dnd_edge_workspace_switch.max_speed =
                    parsed_value!(error, parse_optional_f64, value, "max_speed");
            }
            NiriField::LayoutBorderActiveColor => values.layout_border_active_color = string(),
            NiriField::LayoutBorderInactiveColor => values.layout_border_inactive_color = string(),
            NiriField::LayoutBorderUrgentColor => values.layout_border_urgent_color = string(),
            NiriField::LayoutFocusRingActiveColor => {
                values.layout_focus_ring_active_color = string();
            }
            NiriField::LayoutFocusRingInactiveColor => {
                values.layout_focus_ring_inactive_color = string();
            }
            NiriField::LayoutFocusRingUrgentColor => {
                values.layout_focus_ring_urgent_color = string();
            }
            NiriField::LayoutShadowOffsetX => {
                values.layout_shadow_offset_x =
                    parsed_value!(error, parse_optional_f64, value, "layout_shadow_offset_x")
            }
            NiriField::LayoutShadowOffsetY => {
                values.layout_shadow_offset_y =
                    parsed_value!(error, parse_optional_f64, value, "layout_shadow_offset_y")
            }
            NiriField::LayoutShadowSoftness => {
                values.layout_shadow_softness =
                    parsed_value!(error, parse_optional_f64, value, "layout_shadow_softness")
            }
            NiriField::LayoutShadowSpread => {
                values.layout_shadow_spread =
                    parsed_value!(error, parse_optional_f64, value, "layout_shadow_spread")
            }
            NiriField::LayoutShadowColor => values.layout_shadow_color = string(),
            NiriField::LayoutShadowInactiveColor => {
                values.layout_shadow_inactive_color = string();
            }
            NiriField::LayoutTabIndicatorGap => {
                values.layout_tab_indicator_gap =
                    parsed_value!(error, parse_optional_f64, value, "layout_tab_indicator_gap")
            }
            NiriField::LayoutTabIndicatorWidth => {
                values.layout_tab_indicator_width = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "layout_tab_indicator_width"
                );
            }
            NiriField::LayoutTabIndicatorLength => {
                values.layout_tab_indicator_length_total_proportion = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "layout_tab_indicator_length_total_proportion"
                );
            }
            NiriField::LayoutTabIndicatorPosition => {
                values.layout_tab_indicator_position = string();
            }
            NiriField::LayoutTabIndicatorGapsBetween => {
                values.layout_tab_indicator_gaps_between_tabs = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "layout_tab_indicator_gaps_between_tabs"
                );
            }
            NiriField::LayoutTabIndicatorCornerRadius => {
                values.layout_tab_indicator_corner_radius = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "layout_tab_indicator_corner_radius"
                );
            }
            NiriField::LayoutTabIndicatorActiveColor => {
                values.layout_tab_indicator_active_color = string();
            }
            NiriField::LayoutTabIndicatorInactiveColor => {
                values.layout_tab_indicator_inactive_color = string();
            }
            NiriField::LayoutTabIndicatorUrgentColor => {
                values.layout_tab_indicator_urgent_color = string();
            }
            NiriField::LayoutInsertHintColor => values.layout_insert_hint_color = string(),
            NiriField::LayoutPresetColumnWidths => {
                let sizes = split_list(value);
                values.layout_preset_column_widths = (!sizes.is_empty()).then_some(sizes);
            }
            NiriField::LayoutDefaultColumnWidth => {
                values.layout_default_column_width = parsed_value!(
                    error,
                    parse_rule_size_field,
                    value,
                    "layout.default-column-width"
                );
            }
            NiriField::LayoutPresetWindowHeights => {
                let sizes = split_list(value);
                values.layout_preset_window_heights = (!sizes.is_empty()).then_some(sizes);
            }
            NiriField::LayoutCenterFocusedColumn => {
                values.layout_center_focused_column = string();
            }
            NiriField::LayoutDefaultColumnDisplay => {
                values.layout_default_column_display = string();
            }
            NiriField::LayoutBackgroundColor => values.layout_background_color = string(),
            NiriField::Animation(kind, field) => match kind {
                NiriAnimationKind::WindowOpen => match field {
                    NiriAnimationField::DurationMs => {
                        values.animations_window_open_ms = parsed_value!(
                            error,
                            parse_optional_u32,
                            value,
                            "animation.duration-ms"
                        );
                    }
                    NiriAnimationField::Curve => {
                        values.animations_window_open_curve =
                            match parse_curve_field(value, "animation.curve") {
                                Ok(curve) => curve,
                                Err(message) => {
                                    *error = Some(message);
                                    return;
                                }
                            };
                    }
                    NiriAnimationField::DampingRatio
                    | NiriAnimationField::Stiffness
                    | NiriAnimationField::Epsilon => {
                        if let Err(message) = update_spring_text(
                            &mut values.animations_window_open_ms,
                            &mut values.animations_window_open_curve,
                            &mut values.animations_window_open_spring,
                            field,
                            value,
                            "animation",
                        ) {
                            *error = Some(message);
                            return;
                        }
                    }
                    NiriAnimationField::CustomShader => {
                        values.animations_window_open_custom_shader = string();
                    }
                    NiriAnimationField::Off => {}
                },
                NiriAnimationKind::WindowClose => match field {
                    NiriAnimationField::DurationMs => {
                        values.animations_window_close_ms = parsed_value!(
                            error,
                            parse_optional_u32,
                            value,
                            "animation.duration-ms"
                        );
                    }
                    NiriAnimationField::Curve => {
                        values.animations_window_close_curve =
                            match parse_curve_field(value, "animation.curve") {
                                Ok(curve) => curve,
                                Err(message) => {
                                    *error = Some(message);
                                    return;
                                }
                            };
                    }
                    NiriAnimationField::DampingRatio
                    | NiriAnimationField::Stiffness
                    | NiriAnimationField::Epsilon => {
                        if let Err(message) = update_spring_text(
                            &mut values.animations_window_close_ms,
                            &mut values.animations_window_close_curve,
                            &mut values.animations_window_close_spring,
                            field,
                            value,
                            "animation",
                        ) {
                            *error = Some(message);
                            return;
                        }
                    }
                    NiriAnimationField::CustomShader => {
                        values.animations_window_close_custom_shader = string();
                    }
                    NiriAnimationField::Off => {}
                },
                _ => {
                    if let Some(animation) = niri_animation_mut(values, kind) {
                        match field {
                            NiriAnimationField::DurationMs => {
                                animation.duration_ms = parsed_value!(
                                    error,
                                    parse_optional_u32,
                                    value,
                                    "animation.duration-ms"
                                );
                            }
                            NiriAnimationField::Curve => {
                                animation.curve = match parse_curve_field(value, "animation.curve")
                                {
                                    Ok(curve) => curve,
                                    Err(message) => {
                                        *error = Some(message);
                                        return;
                                    }
                                };
                            }
                            NiriAnimationField::DampingRatio
                            | NiriAnimationField::Stiffness
                            | NiriAnimationField::Epsilon => {
                                if let Err(message) = update_spring_text(
                                    &mut animation.duration_ms,
                                    &mut animation.curve,
                                    &mut animation.spring,
                                    field,
                                    value,
                                    "animation",
                                ) {
                                    *error = Some(message);
                                    return;
                                }
                            }
                            NiriAnimationField::CustomShader => {
                                animation.custom_shader = string();
                            }
                            NiriAnimationField::Off => {}
                        }
                    }
                }
            },
            NiriField::KeyboardXkbRules => values.keyboard_xkb_rules = string(),
            NiriField::KeyboardXkbModel => values.keyboard_xkb_model = string(),
            NiriField::KeyboardXkbVariant => values.keyboard_xkb_variant = string(),
            NiriField::KeyboardXkbOptions => values.keyboard_xkb_options = string(),
            NiriField::KeyboardXkbFile => values.keyboard_xkb_file = string(),
            NiriField::TouchpadClickMethod => values.touchpad_click_method = string(),
            NiriField::TouchpadScrollMethod => values.touchpad_scroll_method = string(),
            NiriField::TouchpadScrollButton => {
                values.touchpad_scroll_button =
                    parsed_value!(error, parse_optional_u32, value, "touchpad_scroll_button")
            }
            NiriField::TouchpadTapButtonMap => values.touchpad_tap_button_map = string(),
            NiriField::TouchpadScrollFactor => {
                values.touchpad_scroll_factor =
                    parsed_value!(error, parse_optional_f64, value, "touchpad_scroll_factor")
            }
            NiriField::MouseScrollMethod => values.mouse_scroll_method = string(),
            NiriField::MouseScrollButton => {
                values.mouse_scroll_button =
                    parsed_value!(error, parse_optional_u32, value, "mouse_scroll_button")
            }
            NiriField::MouseScrollFactor => {
                values.mouse_scroll_factor =
                    parsed_value!(error, parse_optional_f64, value, "mouse_scroll_factor")
            }
            NiriField::FocusFollowsMouseMaxScroll => {
                values.input_focus_follows_mouse_max_scroll_amount = string();
            }
            NiriField::WarpMouseToFocusMode => {
                values.input_warp_mouse_to_focus_mode = string();
            }
            NiriField::CursorHideAfterInactiveMs => {
                values.cursor_hide_after_inactive_ms = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "cursor_hide_after_inactive_ms"
                );
            }
            NiriField::OverviewShadowOffsetX => {
                let parsed = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "overview.workspace-shadow.offset.x"
                );
                values
                    .overview_workspace_shadow
                    .get_or_insert_with(Default::default)
                    .offset
                    .get_or_insert_with(Default::default)
                    .x = parsed;
            }
            NiriField::OverviewShadowOffsetY => {
                let parsed = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "overview.workspace-shadow.offset.y"
                );
                values
                    .overview_workspace_shadow
                    .get_or_insert_with(Default::default)
                    .offset
                    .get_or_insert_with(Default::default)
                    .y = parsed;
            }
            NiriField::SwitchLidOpen => {
                let command = split_quoted(value);
                values.switch_events.lid_open = (!command.is_empty()).then_some(command);
            }
            NiriField::SwitchLidClose => {
                let command = split_quoted(value);
                values.switch_events.lid_close = (!command.is_empty()).then_some(command);
            }
            NiriField::SwitchTabletModeOn => {
                let command = split_quoted(value);
                values.switch_events.tablet_mode_on = (!command.is_empty()).then_some(command);
            }
            NiriField::SwitchTabletModeOff => {
                let command = split_quoted(value);
                values.switch_events.tablet_mode_off = (!command.is_empty()).then_some(command);
            }
            NiriField::RecentWindowsDebounceMs => {
                values.recent_windows_debounce_ms = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "recent_windows_debounce_ms"
                );
            }
            NiriField::RecentWindowsOpenDelayMs => {
                values.recent_windows_open_delay_ms = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "recent_windows_open_delay_ms"
                );
            }
            NiriField::RecentWindowsHighlightActiveColor => {
                values.recent_windows_highlight_active_color = string();
            }
            NiriField::RecentWindowsHighlightUrgentColor => {
                values.recent_windows_highlight_urgent_color = string();
            }
            NiriField::RecentWindowsHighlightPadding => {
                values.recent_windows_highlight_padding = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "recent_windows_highlight_padding"
                );
            }
            NiriField::RecentWindowsHighlightCornerRadius => {
                values.recent_windows_highlight_corner_radius = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "recent_windows_highlight_corner_radius"
                );
            }
            NiriField::RecentWindowsPreviewsMaxHeight => {
                values.recent_windows_previews_max_height = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "recent_windows_previews_max_height"
                );
            }
            NiriField::RecentWindowsPreviewsMaxScale => {
                values.recent_windows_previews_max_scale = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "recent_windows_previews_max_scale"
                );
            }
            NiriField::LayoutBorderActiveGradient
            | NiriField::LayoutBorderInactiveGradient
            | NiriField::LayoutBorderUrgentGradient
            | NiriField::LayoutFocusRingActiveGradient
            | NiriField::LayoutFocusRingInactiveGradient
            | NiriField::LayoutFocusRingUrgentGradient
            | NiriField::LayoutTabIndicatorActiveGradient
            | NiriField::LayoutTabIndicatorInactiveGradient
            | NiriField::LayoutTabIndicatorUrgentGradient
            | NiriField::LayoutInsertHintGradient => {
                let Some(target) = niri_gradient_mut(values, field) else {
                    return;
                };
                if value.trim().is_empty() {
                    *target = None;
                } else {
                    match niri::NiriGradient::parse_spec(value) {
                        Ok(gradient) => *target = Some(gradient),
                        Err(message) => {
                            *error = Some(message);
                            return;
                        }
                    }
                }
            }
            NiriField::AnimationsOn
            | NiriField::AnimationsOff
            | NiriField::KeyboardNumlock
            | NiriField::TouchpadTap
            | NiriField::TouchpadNaturalScroll
            | NiriField::TouchpadDwt
            | NiriField::MouseNaturalScroll
            | NiriField::HotkeySkip
            | NiriField::HotCornersOff
            | NiriField::HotCornerTopLeft
            | NiriField::HotCornerTopRight
            | NiriField::HotCornerBottomLeft
            | NiriField::HotCornerBottomRight
            | NiriField::ClipboardDisablePrimary
            | NiriField::XwaylandOff
            | NiriField::InputDisablePowerKey
            | NiriField::InputWorkspaceBackAndForth
            | NiriField::TrackpointOff
            | NiriField::TrackpointNaturalScroll
            | NiriField::TrackpointScrollButtonLock
            | NiriField::TrackpointLeftHanded
            | NiriField::TrackpointMiddleEmulation
            | NiriField::OverviewShadowOff
            | NiriField::TrackballOff
            | NiriField::TrackballNaturalScroll
            | NiriField::TrackballScrollButtonLock
            | NiriField::TrackballLeftHanded
            | NiriField::TrackballMiddleEmulation
            | NiriField::TabletOff
            | NiriField::TabletLeftHanded
            | NiriField::TouchOff => {}
            _ => {}
        }
        if let Some(kind) = spring_kind
            && let Some(form) = &mut self.niri_form
        {
            form.invalidate_raw_main_fields(&niri_easing_fields(kind));
        }
        self.render_niri_draft();
    }

    fn clear_niri_spring(&mut self, kind: NiriAnimationKind) {
        {
            let Some(form) = &mut self.niri_form else {
                return;
            };
            match kind {
                NiriAnimationKind::WindowOpen => {
                    form.values.animations_window_open_spring = None;
                }
                NiriAnimationKind::WindowClose => {
                    form.values.animations_window_close_spring = None;
                }
                _ => {
                    if let Some(animation) = niri_animation_mut(&mut form.values, kind) {
                        animation.spring = None;
                    }
                }
            }
            form.invalidate_raw_main_matching(|field| niri_spring_field_kind(field) == Some(kind));
        }
        self.render_niri_draft();
    }

    fn update_niri_bool(&mut self, field: NiriField, value: bool) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let values = &mut form.values;
        match field {
            NiriField::AnimationsOff => {
                values.animations_off = Some(value);
                if value {
                    values.animations_on = None;
                }
            }
            NiriField::AnimationsOn => {
                values.animations_on = Some(value);
                if value {
                    values.animations_off = None;
                }
            }
            NiriField::WindowOpenOff => values.animations_window_open_off = Some(value),
            NiriField::WindowCloseOff => values.animations_window_close_off = Some(value),
            NiriField::KeyboardNumlock => values.keyboard_numlock = Some(value),
            NiriField::TouchpadTap => values.touchpad_tap = Some(value),
            NiriField::TouchpadNaturalScroll => values.touchpad_natural_scroll = Some(value),
            NiriField::TouchpadDwt => values.touchpad_dwt = Some(value),
            NiriField::MouseNaturalScroll => values.mouse_natural_scroll = Some(value),
            NiriField::HotkeySkip => values.hotkey_overlay_skip_at_startup = Some(value),
            NiriField::HotCornersOff => values.gestures.hot_corners_off = value,
            NiriField::HotCornerTopLeft => set_hot_corner(values, "top-left", value),
            NiriField::HotCornerTopRight => set_hot_corner(values, "top-right", value),
            NiriField::HotCornerBottomLeft => set_hot_corner(values, "bottom-left", value),
            NiriField::HotCornerBottomRight => set_hot_corner(values, "bottom-right", value),
            NiriField::ClipboardDisablePrimary => {
                values.clipboard_disable_primary = Some(value);
            }
            NiriField::XwaylandOff => {
                values.xwayland_satellite_off = Some(value);
                if value {
                    values.xwayland_satellite_on = None;
                }
            }
            NiriField::InputDisablePowerKey => values.input_disable_power_key = Some(value),
            NiriField::InputWorkspaceBackAndForth => {
                values.input_workspace_back_and_forth = Some(value);
            }
            NiriField::TrackpointOff => values.input_trackpoint.off = Some(value),
            NiriField::OverviewShadowOff => {
                values
                    .overview_workspace_shadow
                    .get_or_insert_with(Default::default)
                    .off = Some(value);
            }
            NiriField::TrackpointNaturalScroll => {
                values.input_trackpoint.natural_scroll = Some(value);
            }
            NiriField::TrackpointScrollButtonLock => {
                values.input_trackpoint.scroll_button_lock = Some(value);
            }
            NiriField::TrackpointLeftHanded => {
                values.input_trackpoint.left_handed = Some(value);
            }
            NiriField::TrackpointMiddleEmulation => {
                values.input_trackpoint.middle_emulation = Some(value);
            }
            NiriField::TrackballOff => values.input_trackball.off = Some(value),
            NiriField::TrackballNaturalScroll => {
                values.input_trackball.natural_scroll = Some(value);
            }
            NiriField::TrackballScrollButtonLock => {
                values.input_trackball.scroll_button_lock = Some(value);
            }
            NiriField::TrackballLeftHanded => {
                values.input_trackball.left_handed = Some(value);
            }
            NiriField::TrackballMiddleEmulation => {
                values.input_trackball.middle_emulation = Some(value);
            }
            NiriField::TabletOff => values.input_tablet.off = Some(value),
            NiriField::TabletLeftHanded => values.input_tablet.left_handed = Some(value),
            NiriField::TouchOff => values.input_touch.off = Some(value),
            NiriField::LayoutBorderOff => values.layout_border_off = Some(value),
            NiriField::LayoutBorderOn => values.layout_border_on = Some(value),
            NiriField::LayoutFocusRingOff => values.layout_focus_ring_off = Some(value),
            NiriField::LayoutFocusRingOn => values.layout_focus_ring_on = Some(value),
            NiriField::LayoutShadowOff => values.layout_shadow_off = Some(value),
            NiriField::LayoutShadowOn => values.layout_shadow_on = Some(value),
            NiriField::LayoutShadowDrawBehind => {
                values.layout_shadow_draw_behind_window = Some(value);
            }
            NiriField::LayoutTabIndicatorOff => values.layout_tab_indicator_off = Some(value),
            NiriField::LayoutTabIndicatorOn => values.layout_tab_indicator_on = Some(value),
            NiriField::LayoutTabIndicatorHideSingle => {
                values.layout_tab_indicator_hide_when_single_tab = Some(value);
            }
            NiriField::LayoutTabIndicatorPlaceWithinColumn => {
                values.layout_tab_indicator_place_within_column = Some(value);
            }
            NiriField::LayoutInsertHintOff => values.layout_insert_hint_off = Some(value),
            NiriField::LayoutInsertHintOn => values.layout_insert_hint_on = Some(value),
            NiriField::LayoutAlwaysCenterSingleColumn => {
                values.layout_always_center_single_column = Some(value);
            }
            NiriField::LayoutEmptyWorkspaceAboveFirst => {
                values.layout_empty_workspace_above_first = Some(value);
            }
            NiriField::Animation(NiriAnimationKind::WindowOpen, NiriAnimationField::Off) => {
                values.animations_window_open_off = Some(value);
            }
            NiriField::Animation(NiriAnimationKind::WindowClose, NiriAnimationField::Off) => {
                values.animations_window_close_off = Some(value);
            }
            NiriField::Animation(kind, NiriAnimationField::Off) => {
                if let Some(animation) = niri_animation_mut(values, kind) {
                    animation.off = Some(value);
                }
            }
            NiriField::Animation(_, _) => {}
            NiriField::TouchpadOff => values.touchpad_off = Some(value),
            NiriField::TouchpadDrag => values.touchpad_drag = Some(value),
            NiriField::TouchpadDragLock => values.touchpad_drag_lock = Some(value),
            NiriField::TouchpadDwtp => values.touchpad_dwtp = Some(value),
            NiriField::TouchpadScrollButtonLock => {
                values.touchpad_scroll_button_lock = Some(value);
            }
            NiriField::TouchpadLeftHanded => values.touchpad_left_handed = Some(value),
            NiriField::TouchpadDisabledOnExternalMouse => {
                values.touchpad_disabled_on_external_mouse = Some(value);
            }
            NiriField::TouchpadMiddleEmulation => {
                values.touchpad_middle_emulation = Some(value);
            }
            NiriField::MouseOff => values.mouse_off = Some(value),
            NiriField::MouseScrollButtonLock => values.mouse_scroll_button_lock = Some(value),
            NiriField::MouseLeftHanded => values.mouse_left_handed = Some(value),
            NiriField::MouseMiddleEmulation => values.mouse_middle_emulation = Some(value),
            NiriField::FocusFollowsMouse => values.input_focus_follows_mouse = Some(value),
            NiriField::WarpMouseToFocus => values.input_warp_mouse_to_focus = Some(value),
            NiriField::CursorHideWhenTyping => values.cursor_hide_when_typing = Some(value),
            NiriField::HotkeyHideNotBound => values.hotkey_overlay_hide_not_bound = Some(value),
            NiriField::XwaylandOn => {
                values.xwayland_satellite_on = Some(value);
                if value {
                    values.xwayland_satellite_off = None;
                }
            }
            NiriField::OverviewShadowOn => {
                values
                    .overview_workspace_shadow
                    .get_or_insert_with(Default::default)
                    .on = Some(value);
            }
            NiriField::RecentWindowsOff => {
                values.recent_windows_off = Some(value);
                if value {
                    values.recent_windows_on = None;
                }
            }
            NiriField::RecentWindowsOn => {
                values.recent_windows_on = Some(value);
                if value {
                    values.recent_windows_off = None;
                }
            }
            _ => {}
        }
        self.render_niri_draft();
    }

    fn render_niri_draft(&mut self) {
        if self.in_raw_commit {
            return;
        }
        let Some(form) = &mut self.niri_form else {
            return;
        };
        if !form.raw_error {
            form.error = None;
        }
        self.mark_draft_render_pending(Component::Niri);
    }

    fn commit_niri_raw(&mut self) {
        let (
            main,
            spawn,
            bind_actions,
            window_rules,
            layer_rules,
            outputs,
            output_layouts,
            workspace_layouts,
        ) = {
            let Some(form) = self.niri_form.as_mut() else {
                return;
            };
            form.error = None;
            form.raw_error = false;
            let dirty_main = std::mem::take(&mut form.raw_dirty_main);
            let main = dirty_main
                .into_iter()
                .filter_map(|key| {
                    form.raw_main
                        .get(&key)
                        .map(|(field, value)| (key, *field, value.clone()))
                })
                .collect::<Vec<_>>();
            let dirty_spawn = std::mem::take(&mut form.raw_dirty_spawn);
            let spawn = dirty_spawn
                .into_iter()
                .filter_map(|index| {
                    form.raw_spawn
                        .get(&index)
                        .map(|value| (index, value.clone()))
                })
                .collect::<Vec<_>>();
            let dirty_bind_actions = std::mem::take(&mut form.raw_dirty_bind_actions);
            let bind_actions = dirty_bind_actions
                .into_iter()
                .filter_map(|index| {
                    form.raw_bind_actions
                        .get(&index)
                        .map(|value| (index, value.clone()))
                })
                .collect::<Vec<_>>();
            let dirty_window_rules = std::mem::take(&mut form.raw_dirty_window_rules);
            let window_rules = dirty_window_rules
                .into_iter()
                .filter_map(|key| {
                    form.raw_window_rules
                        .get(&key)
                        .map(|value| (key, value.clone()))
                })
                .collect::<Vec<_>>();
            let dirty_layer_rules = std::mem::take(&mut form.raw_dirty_layer_rules);
            let layer_rules = dirty_layer_rules
                .into_iter()
                .filter_map(|key| {
                    form.raw_layer_rules
                        .get(&key)
                        .map(|value| (key, value.clone()))
                })
                .collect::<Vec<_>>();
            let dirty_outputs = std::mem::take(&mut form.raw_dirty_outputs);
            let outputs = dirty_outputs
                .into_iter()
                .filter_map(|key| form.raw_outputs.get(&key).map(|value| (key, value.clone())))
                .collect::<Vec<_>>();
            let dirty_output_layouts = std::mem::take(&mut form.raw_dirty_output_layouts);
            let output_layouts = dirty_output_layouts
                .into_iter()
                .filter_map(|key| {
                    form.raw_output_layouts
                        .get(&key)
                        .map(|value| (key, value.clone()))
                })
                .collect::<Vec<_>>();
            let dirty_workspace_layouts = std::mem::take(&mut form.raw_dirty_workspace_layouts);
            let workspace_layouts = dirty_workspace_layouts
                .into_iter()
                .filter_map(|key| {
                    form.raw_workspace_layouts
                        .get(&key)
                        .map(|value| (key, value.clone()))
                })
                .collect::<Vec<_>>();
            (
                main,
                spawn,
                bind_actions,
                window_rules,
                layer_rules,
                outputs,
                output_layouts,
                workspace_layouts,
            )
        };
        self.in_raw_commit = true;
        let mut first_error = None;
        let mut failed_main = BTreeSet::new();
        let mut failed_spawn = BTreeSet::new();
        let mut failed_bind_actions = BTreeSet::new();
        let mut failed_window_rules = BTreeSet::new();
        let mut failed_layer_rules = BTreeSet::new();
        let mut failed_outputs = BTreeSet::new();
        let mut failed_output_layouts = BTreeSet::new();
        let mut failed_workspace_layouts = BTreeSet::new();
        let (spring_main, other_main): (Vec<_>, Vec<_>) = main
            .into_iter()
            .partition(|(_, field, _)| niri_spring_field_kind(*field).is_some());
        for (key, field, value) in spring_main.into_iter().chain(other_main) {
            if self
                .niri_form
                .as_ref()
                .is_some_and(|form| !form.raw_main.contains_key(&key))
            {
                continue;
            }
            if let Some(form) = &mut self.niri_form {
                form.error = None;
            }
            self.apply_niri_text_now(field, &value);
            record_raw_failure(
                self.niri_form.as_ref().and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed_main,
                key,
            );
        }
        for (index, value) in spawn {
            if let Some(form) = &mut self.niri_form {
                form.error = None;
            }
            self.apply_niri_spawn_now(index, &value);
            record_raw_failure(
                self.niri_form.as_ref().and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed_spawn,
                index,
            );
        }
        for (index, value) in bind_actions {
            if let Some(form) = &mut self.niri_form {
                form.error = None;
            }
            self.apply_niri_bind_actions_now(index, &value);
            record_raw_failure(
                self.niri_form.as_ref().and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed_bind_actions,
                index,
            );
        }
        for ((index, field), value) in window_rules {
            if let Some(form) = &mut self.niri_form {
                form.error = None;
            }
            self.apply_niri_window_rule_text_now(index, field, &value);
            record_raw_failure(
                self.niri_form.as_ref().and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed_window_rules,
                (index, field),
            );
        }
        for ((index, field), value) in layer_rules {
            if let Some(form) = &mut self.niri_form {
                form.error = None;
            }
            self.apply_niri_layer_rule_text_now(index, field, &value);
            record_raw_failure(
                self.niri_form.as_ref().and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed_layer_rules,
                (index, field),
            );
        }
        for ((index, field), value) in outputs {
            if let Some(form) = &mut self.niri_form {
                form.error = None;
            }
            self.apply_niri_output_now(index, field, &value);
            record_raw_failure(
                self.niri_form.as_ref().and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed_outputs,
                (index, field),
            );
        }
        for ((index, field), value) in output_layouts {
            if let Some(form) = &mut self.niri_form {
                form.error = None;
            }
            self.apply_niri_output_layout_text_now(index, field, &value);
            record_raw_failure(
                self.niri_form.as_ref().and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed_output_layouts,
                (index, field),
            );
        }
        for ((index, field), value) in workspace_layouts {
            if let Some(form) = &mut self.niri_form {
                form.error = None;
            }
            self.apply_niri_workspace_layout_text_now(index, field, &value);
            record_raw_failure(
                self.niri_form.as_ref().and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed_workspace_layouts,
                (index, field),
            );
        }
        self.in_raw_commit = false;
        if let Some(form) = &mut self.niri_form {
            form.raw_dirty_main.extend(failed_main);
            form.raw_dirty_spawn.extend(failed_spawn);
            form.raw_dirty_bind_actions.extend(failed_bind_actions);
            form.raw_dirty_window_rules.extend(failed_window_rules);
            form.raw_dirty_layer_rules.extend(failed_layer_rules);
            form.raw_dirty_outputs.extend(failed_outputs);
            form.raw_dirty_output_layouts.extend(failed_output_layouts);
            form.raw_dirty_workspace_layouts
                .extend(failed_workspace_layouts);
            form.error = first_error;
            form.raw_error = form.error.is_some();
        }
    }

    fn flush_niri_draft(&mut self, clear_error: bool) {
        self.commit_niri_raw();
        self.draft_render_pending.remove(&Component::Niri);
        self.validation_cache.remove(&Component::Niri);
        *self.draft_render_count.entry(Component::Niri).or_default() += 1;
        let result = {
            let Some(form) = &self.niri_form else {
                return;
            };
            niri::apply::apply_full(&form.baseline, &form.values)
        };
        match result {
            Ok(draft) => {
                if let Some(form) = &mut self.niri_form
                    && clear_error
                    && !form.raw_error
                {
                    form.error = None;
                }
                if let Some(editor) = self.editors.get_mut(&Component::Niri) {
                    editor.draft = draft.into_bytes();
                    editor.dirty = editor.draft != editor.original;
                    editor.notice = None;
                }
            }
            Err(error) => {
                if let Some(form) = &mut self.niri_form {
                    form.error = Some(error.to_string());
                    form.raw_error = form.has_raw_entries();
                }
            }
        }
    }

    fn rebuild_greetd_form(&mut self) {
        self.draft_render_pending.remove(&Component::Greetd);
        let Some(editor) = self.editors.get(&Component::Greetd) else {
            self.greetd_form = None;
            return;
        };
        let source = String::from_utf8(editor.draft.clone());
        let form = match source {
            Ok(source) => match GreetdConfig::parse(source) {
                Ok(baseline) => {
                    let values = baseline.values().clone();
                    let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
                    GreetdForm {
                        baseline,
                        values,
                        render_cache,
                        error: None,
                        raw: BTreeMap::new(),
                        raw_dirty: BTreeSet::new(),
                        raw_error: false,
                    }
                }
                Err(error) => {
                    let baseline =
                        GreetdConfig::parse_unvalidated("").expect("empty greetd baseline parses");
                    let values = GreetdValues::default();
                    let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
                    GreetdForm {
                        baseline,
                        values,
                        render_cache,
                        error: Some(error.to_string()),
                        raw: BTreeMap::new(),
                        raw_dirty: BTreeSet::new(),
                        raw_error: false,
                    }
                }
            },
            Err(error) => {
                let baseline =
                    GreetdConfig::parse_unvalidated("").expect("empty greetd baseline parses");
                let values = GreetdValues::default();
                let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
                GreetdForm {
                    baseline,
                    values,
                    render_cache,
                    error: Some(error.to_string()),
                    raw: BTreeMap::new(),
                    raw_dirty: BTreeSet::new(),
                    raw_error: false,
                }
            }
        };
        self.greetd_form = Some(form);
        *self.form_cache_builds.entry(Component::Greetd).or_default() += 1;
    }

    fn update_greetd_text(&mut self, field: GreetdField, value: &str) {
        if let Some(form) = &mut self.greetd_form {
            let key = greetd_raw_key(field);
            form.raw.insert(key.clone(), (field, value.to_owned()));
            form.raw_dirty.insert(key);
            self.mark_draft_render_pending(Component::Greetd);
        }
    }

    fn apply_greetd_text_now(&mut self, field: GreetdField, value: &str) {
        let Some(form) = &mut self.greetd_form else {
            return;
        };
        let option = (!value.is_empty()).then(|| value.to_owned());
        match field {
            GreetdField::TerminalVt => {
                form.values.terminal.get_or_insert_with(Default::default).vt =
                    option.map(|value| match value.parse::<i64>() {
                        Ok(number) => toml::Value::Integer(number),
                        Err(_) => toml::Value::String(value),
                    });
            }
            GreetdField::GeneralRunfile => {
                form.values
                    .general
                    .get_or_insert_with(Default::default)
                    .runfile = option;
            }
            GreetdField::GeneralService => {
                form.values
                    .general
                    .get_or_insert_with(Default::default)
                    .service = option;
            }
            GreetdField::DefaultCommand => {
                form.values
                    .default_session
                    .get_or_insert_with(Default::default)
                    .command = option;
            }
            GreetdField::DefaultUser => {
                form.values
                    .default_session
                    .get_or_insert_with(Default::default)
                    .user = option;
            }
            GreetdField::DefaultService => {
                form.values
                    .default_session
                    .get_or_insert_with(Default::default)
                    .service = option;
            }
            GreetdField::InitialCommand => {
                form.values
                    .initial_session
                    .get_or_insert_with(Default::default)
                    .command = option;
            }
            GreetdField::InitialUser => {
                form.values
                    .initial_session
                    .get_or_insert_with(Default::default)
                    .user = option;
            }
            GreetdField::InitialService => {
                form.values
                    .initial_session
                    .get_or_insert_with(Default::default)
                    .service = option;
            }
            GreetdField::TerminalSwitch | GreetdField::GeneralSourceProfile => {}
        }
        self.render_greetd_draft();
    }

    fn update_greetd_bool(&mut self, field: GreetdField, value: bool) {
        let Some(form) = &mut self.greetd_form else {
            return;
        };
        match field {
            GreetdField::TerminalSwitch => {
                form.values
                    .terminal
                    .get_or_insert_with(Default::default)
                    .switch = Some(value);
            }
            GreetdField::GeneralSourceProfile => {
                form.values
                    .general
                    .get_or_insert_with(Default::default)
                    .source_profile = Some(value);
            }
            _ => {}
        }
        self.render_greetd_draft();
    }

    fn render_greetd_draft(&mut self) {
        if self.in_raw_commit {
            return;
        }
        let Some(form) = &mut self.greetd_form else {
            return;
        };
        if !form.raw_error {
            form.error = None;
        }
        self.mark_draft_render_pending(Component::Greetd);
    }

    fn commit_greetd_raw(&mut self) {
        let entries: Vec<(String, GreetdField, String)> = {
            let Some(form) = self.greetd_form.as_mut() else {
                return;
            };
            form.error = None;
            form.raw_error = false;
            let dirty = std::mem::take(&mut form.raw_dirty);
            dirty
                .into_iter()
                .filter_map(|key| {
                    form.raw
                        .get(&key)
                        .map(|(field, value)| (key, *field, value.clone()))
                })
                .collect()
        };
        self.in_raw_commit = true;
        let mut first_error = None;
        let mut failed = BTreeSet::new();
        for (key, field, value) in entries {
            if let Some(form) = &mut self.greetd_form {
                form.error = None;
            }
            self.apply_greetd_text_now(field, &value);
            record_raw_failure(
                self.greetd_form
                    .as_ref()
                    .and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed,
                key,
            );
        }
        self.in_raw_commit = false;
        if let Some(form) = &mut self.greetd_form {
            form.raw_dirty.extend(failed);
            form.error = first_error;
            form.raw_error = form.error.is_some();
        }
    }

    fn flush_greetd_draft(&mut self, clear_error: bool) {
        self.commit_greetd_raw();
        self.draft_render_pending.remove(&Component::Greetd);
        self.validation_cache.remove(&Component::Greetd);
        *self
            .draft_render_count
            .entry(Component::Greetd)
            .or_default() += 1;
        let result = {
            let Some(form) = &mut self.greetd_form else {
                return;
            };
            let GreetdForm {
                baseline,
                values,
                render_cache,
                ..
            } = form;
            greetd::apply::apply_cached(baseline, render_cache, values)
        };
        match result {
            Ok(draft) => {
                if let Some(form) = &mut self.greetd_form
                    && clear_error
                    && !form.raw_error
                {
                    form.error = None;
                }
                if let Some(editor) = self.editors.get_mut(&Component::Greetd) {
                    editor.draft = draft.into_bytes();
                    editor.dirty = editor.draft != editor.original;
                    editor.notice = None;
                }
            }
            Err(error) => {
                if let Some(form) = &mut self.greetd_form {
                    form.error = Some(error.to_string());
                    form.raw_error = !form.raw.is_empty();
                }
            }
        }
    }

    fn rebuild_log_notify_form(&mut self) {
        self.draft_render_pending.remove(&Component::LogNotify);
        let Some(editor) = self.editors.get(&Component::LogNotify) else {
            self.log_notify_form = None;
            return;
        };
        let source = String::from_utf8(editor.draft.clone());
        let form = match source {
            Ok(source) => match LogNotifyConfig::parse(source) {
                Ok(baseline) => {
                    let values = baseline.values().clone();
                    let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
                    LogNotifyForm {
                        baseline,
                        values,
                        render_cache,
                        error: None,
                    }
                }
                Err(error) => {
                    let baseline = LogNotifyConfig::parse_unvalidated("")
                        .expect("empty log-notify baseline parses");
                    let values = LogNotifyValues::default();
                    let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
                    LogNotifyForm {
                        baseline,
                        values,
                        render_cache,
                        error: Some(error.to_string()),
                    }
                }
            },
            Err(error) => {
                let baseline = LogNotifyConfig::parse_unvalidated("")
                    .expect("empty log-notify baseline parses");
                let values = LogNotifyValues::default();
                let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
                LogNotifyForm {
                    baseline,
                    values,
                    render_cache,
                    error: Some(error.to_string()),
                }
            }
        };
        self.log_notify_form = Some(form);
        *self
            .form_cache_builds
            .entry(Component::LogNotify)
            .or_default() += 1;
    }

    fn update_log_notify_text(&mut self, field: LogNotifyField, value: &str) {
        let Some(form) = &mut self.log_notify_form else {
            return;
        };
        match field {
            LogNotifyField::GeneralLineCap => {
                if value.trim().is_empty() {
                    form.values
                        .general
                        .get_or_insert_with(Default::default)
                        .line_cap_bytes = None;
                } else {
                    let Ok(parsed) = value.trim().parse::<usize>() else {
                        form.error = Some("line_cap_bytes must be a positive integer".to_owned());
                        return;
                    };
                    form.values
                        .general
                        .get_or_insert_with(Default::default)
                        .line_cap_bytes = Some(parsed);
                }
            }
            LogNotifyField::GeneralDroppedLog => {
                let general = form.values.general.get_or_insert_with(Default::default);
                general.dropped_log = (!value.is_empty()).then(|| value.to_owned());
            }
            LogNotifyField::GeneralDroppedLogMaxBytes => {
                if value.trim().is_empty() {
                    form.values
                        .general
                        .get_or_insert_with(Default::default)
                        .dropped_log_max_bytes = None;
                } else {
                    let Ok(parsed) = value.trim().parse::<usize>() else {
                        form.error =
                            Some("dropped_log_max_bytes must be a non-negative integer".to_owned());
                        return;
                    };
                    form.values
                        .general
                        .get_or_insert_with(Default::default)
                        .dropped_log_max_bytes = Some(parsed);
                }
            }
            LogNotifyField::GeneralDroppedLogBackups => {
                if value.trim().is_empty() {
                    form.values
                        .general
                        .get_or_insert_with(Default::default)
                        .dropped_log_backups = None;
                } else {
                    let Ok(parsed) = value.trim().parse::<usize>() else {
                        form.error =
                            Some("dropped_log_backups must be a non-negative integer".to_owned());
                        return;
                    };
                    form.values
                        .general
                        .get_or_insert_with(Default::default)
                        .dropped_log_backups = Some(parsed);
                }
            }
            LogNotifyField::SourcePath(index) => {
                if let Some(source) = form.values.sources.get_mut(index) {
                    source.path = Some(value.to_owned());
                }
            }
            LogNotifyField::SourcePattern(index) => {
                if let Some(source) = form.values.sources.get_mut(index) {
                    source.pattern = Some(value.to_owned());
                }
            }
            LogNotifyField::SourceSummary(index) => {
                if let Some(source) = form.values.sources.get_mut(index) {
                    source.summary = Some(value.to_owned());
                }
            }
            LogNotifyField::SourceBody(index) => {
                if let Some(source) = form.values.sources.get_mut(index) {
                    source.body = (!value.is_empty()).then(|| value.to_owned());
                }
            }
            LogNotifyField::SourceCooldown(index) => {
                let Some(source) = form.values.sources.get_mut(index) else {
                    return;
                };
                if value.trim().is_empty() {
                    source.cooldown_secs = None;
                } else {
                    let Ok(parsed) = value.trim().parse::<u64>() else {
                        form.error =
                            Some("cooldown_secs must be a non-negative integer".to_owned());
                        return;
                    };
                    source.cooldown_secs = Some(parsed);
                }
            }
            LogNotifyField::SourceQueueCapacity(index) => {
                let Some(source) = form.values.sources.get_mut(index) else {
                    return;
                };
                if value.trim().is_empty() {
                    source.queue_capacity = None;
                } else {
                    let Ok(parsed) = value.trim().parse::<usize>() else {
                        form.error = Some("queue_capacity must be a positive integer".to_owned());
                        return;
                    };
                    source.queue_capacity = Some(parsed);
                }
            }
            LogNotifyField::SourceUrgency(_) => {}
        }
        form.error = None;
        self.render_log_notify_draft();
    }

    fn update_log_notify_enabled(&mut self, index: usize, value: bool) {
        if let Some(form) = &mut self.log_notify_form
            && let Some(source) = form.values.sources.get_mut(index)
        {
            source.enabled = Some(value);
            form.error = None;
            self.render_log_notify_draft();
        }
    }

    fn update_log_notify_urgency(&mut self, index: usize, value: &str) {
        if let Some(form) = &mut self.log_notify_form
            && let Some(source) = form.values.sources.get_mut(index)
        {
            source.urgency = Some(match value {
                "low" => LogNotifyUrgency::Low,
                "critical" => LogNotifyUrgency::Critical,
                _ => LogNotifyUrgency::Normal,
            });
            form.error = None;
            self.render_log_notify_draft();
        }
    }

    fn add_log_notify_source(&mut self) {
        if let Some(form) = &mut self.log_notify_form {
            form.values.sources.push(LogNotifySource {
                path: Some("/var/log/app.log".to_owned()),
                pattern: Some("ERROR".to_owned()),
                summary: Some("error".to_owned()),
                body: Some("{line}".to_owned()),
                urgency: Some(LogNotifyUrgency::Normal),
                cooldown_secs: None,
                queue_capacity: None,
                enabled: Some(true),
            });
            form.error = None;
            self.render_log_notify_draft();
        }
    }

    fn delete_log_notify_source(&mut self, index: usize) {
        if let Some(form) = &mut self.log_notify_form
            && index < form.values.sources.len()
        {
            form.values.sources.remove(index);
            form.error = None;
            self.render_log_notify_draft();
        }
    }

    fn move_log_notify_source(&mut self, index: usize, delta: i32) {
        let Some(form) = &mut self.log_notify_form else {
            return;
        };
        let len = form.values.sources.len();
        if len < 2 || index >= len {
            return;
        }
        let target = if delta < 0 {
            index.saturating_sub(1)
        } else if index + 1 < len {
            index + 1
        } else {
            index
        };
        if target != index {
            form.values.sources.swap(index, target);
            form.error = None;
            self.render_log_notify_draft();
        }
    }

    fn render_log_notify_draft(&mut self) {
        if self.in_raw_commit {
            return;
        }
        self.mark_draft_render_pending(Component::LogNotify);
    }

    fn flush_log_notify_draft(&mut self, clear_error: bool) {
        self.draft_render_pending.remove(&Component::LogNotify);
        self.validation_cache.remove(&Component::LogNotify);
        *self
            .draft_render_count
            .entry(Component::LogNotify)
            .or_default() += 1;
        let result = {
            let Some(form) = &mut self.log_notify_form else {
                return;
            };
            let LogNotifyForm {
                baseline,
                values,
                render_cache,
                ..
            } = form;
            log_notify::apply::apply_cached(baseline, render_cache, values)
        };
        match result {
            Ok(draft) => {
                if let Some(form) = &mut self.log_notify_form
                    && clear_error
                {
                    form.error = None;
                }
                if let Some(editor) = self.editors.get_mut(&Component::LogNotify) {
                    editor.draft = draft.into_bytes();
                    editor.dirty = editor.draft != editor.original;
                    editor.notice = None;
                }
            }
            Err(error) => {
                if let Some(form) = &mut self.log_notify_form {
                    form.error = Some(error.to_string());
                }
            }
        }
    }

    fn copy_log_notify_system_config(&mut self) -> Task<Message> {
        self.ensure_editor(Component::LogNotify);
        let result: Result<(), String> = (|| {
            let path = self.component_path(Component::LogNotify)?;
            let system = self
                .args
                .log_notify_system_config
                .as_deref()
                .unwrap_or_else(|| {
                    Path::new(desktop_settings_core::paths::LOG_NOTIFY_SYSTEM_CONFIG)
                });
            let bytes = guard::read_optional(system)
                .map_err(|error| error.to_string())?
                .ok_or_else(|| format!("system config not found: {}", system.display()))?;
            let validator = self
                .detection
                .log_notify
                .clone()
                .ok_or_else(|| "log-notify not found on PATH".to_owned())?;
            apply::apply(&path, &[], &bytes, false, |proposed| {
                validate::validate_log_notify(&validator, proposed)
            })
            .map_err(|error| error.to_string())?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                let _ = self.reload_component(Component::LogNotify);
                let notice = self.tr("log-notify-copied", &[]);
                if let Some(editor) = self.editors.get_mut(&Component::LogNotify) {
                    editor.notice = Some(notice);
                }
            }
            Err(error) => {
                if let Some(editor) = self.editors.get_mut(&Component::LogNotify) {
                    editor.read_error = Some(error);
                }
            }
        }
        Task::none()
    }

    fn rebuild_regreet_form(&mut self) {
        self.draft_render_pending.remove(&Component::Regreet);
        let Some(editor) = self.editors.get(&Component::Regreet) else {
            self.regreet_form = None;
            return;
        };
        let source = String::from_utf8(editor.draft.clone());
        let (baseline, error) = match source {
            Ok(source) => match RegreetConfig::parse(source) {
                Ok(baseline) => (baseline, None),
                Err(error) => (
                    RegreetConfig::parse_unvalidated("").expect("empty ReGreet baseline parses"),
                    Some(error.to_string()),
                ),
            },
            Err(_) => (
                RegreetConfig::parse_unvalidated("").expect("empty ReGreet baseline parses"),
                Some("ReGreet config is not UTF-8".to_owned()),
            ),
        };
        let env_rows = baseline
            .values()
            .env
            .iter()
            .flat_map(|env| env.iter().map(|(key, value)| (key.clone(), value.clone())))
            .collect();
        let values = baseline.values().clone();
        let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
        self.regreet_form = Some(RegreetForm {
            values,
            baseline,
            env_rows,
            render_cache,
            error,
            raw: BTreeMap::new(),
            raw_dirty: BTreeSet::new(),
            raw_error: false,
        });
        *self
            .form_cache_builds
            .entry(Component::Regreet)
            .or_default() += 1;
    }

    fn update_regreet_text(&mut self, field: RegreetField, value: &str) {
        if matches!(
            field,
            RegreetField::BackgroundFit
                | RegreetField::ClockJustification
                | RegreetField::ClockValign
                | RegreetField::ClockHalign
        ) {
            self.apply_regreet_text_now(field, value);
            return;
        }
        if let Some(form) = &mut self.regreet_form {
            let key = regreet_raw_key(field);
            form.raw.insert(key.clone(), (field, value.to_owned()));
            form.raw_dirty.insert(key);
            self.mark_draft_render_pending(Component::Regreet);
        }
    }

    fn apply_regreet_text_now(&mut self, field: RegreetField, value: &str) {
        let Some(form) = &mut self.regreet_form else {
            return;
        };
        let RegreetForm { values, error, .. } = form;
        let option = (!value.is_empty()).then(|| value.to_owned());
        let words = |value: &str| -> Option<Vec<String>> {
            let words: Vec<String> = value.split_whitespace().map(str::to_owned).collect();
            (!words.is_empty()).then_some(words)
        };
        match field {
            RegreetField::BackgroundPath => {
                values.background.get_or_insert_with(Default::default).path = option;
            }
            RegreetField::BackgroundFit => {
                values.background.get_or_insert_with(Default::default).fit = option;
            }
            RegreetField::GtkCursorTheme => {
                values
                    .gtk
                    .get_or_insert_with(Default::default)
                    .cursor_theme_name = option;
            }
            RegreetField::GtkFont => {
                values.gtk.get_or_insert_with(Default::default).font_name = option;
            }
            RegreetField::GtkIconTheme => {
                values
                    .gtk
                    .get_or_insert_with(Default::default)
                    .icon_theme_name = option;
            }
            RegreetField::GtkTheme => {
                values.gtk.get_or_insert_with(Default::default).theme_name = option;
            }
            RegreetField::Greeting => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .greeting_msg = option;
            }
            RegreetField::ClockFormat => {
                values
                    .widget
                    .get_or_insert_with(Default::default)
                    .clock
                    .get_or_insert_with(Default::default)
                    .format = option;
            }
            RegreetField::ClockResolution => {
                values
                    .widget
                    .get_or_insert_with(Default::default)
                    .clock
                    .get_or_insert_with(Default::default)
                    .resolution = option;
            }
            RegreetField::ClockTimezone => {
                values
                    .widget
                    .get_or_insert_with(Default::default)
                    .clock
                    .get_or_insert_with(Default::default)
                    .timezone = option;
            }
            RegreetField::ClockLabelWidth => {
                values
                    .widget
                    .get_or_insert_with(Default::default)
                    .clock
                    .get_or_insert_with(Default::default)
                    .label_width =
                    parsed_value!(error, parse_optional_i64, value, "widget.clock.label_width");
            }
            RegreetField::ClockLocale => {
                values
                    .widget
                    .get_or_insert_with(Default::default)
                    .clock
                    .get_or_insert_with(Default::default)
                    .locale = option;
            }
            RegreetField::ClockJustification => {
                values
                    .widget
                    .get_or_insert_with(Default::default)
                    .clock
                    .get_or_insert_with(Default::default)
                    .justification = option;
            }
            RegreetField::ClockValign => {
                values
                    .widget
                    .get_or_insert_with(Default::default)
                    .clock
                    .get_or_insert_with(Default::default)
                    .valign = option;
            }
            RegreetField::ClockHalign => {
                values
                    .widget
                    .get_or_insert_with(Default::default)
                    .clock
                    .get_or_insert_with(Default::default)
                    .halign = option;
            }
            RegreetField::Reboot => {
                values.commands.get_or_insert_with(Default::default).reboot = words(value);
            }
            RegreetField::Poweroff => {
                values
                    .commands
                    .get_or_insert_with(Default::default)
                    .poweroff = words(value);
            }
            RegreetField::X11Prefix => {
                values
                    .commands
                    .get_or_insert_with(Default::default)
                    .x11_prefix = words(value);
            }
            RegreetField::SkipSelection
            | RegreetField::GtkDarkTheme
            | RegreetField::GtkCursorBlink => {}
        }
        self.render_regreet_draft();
    }

    fn update_regreet_bool(&mut self, field: RegreetField, value: bool) {
        let Some(form) = &mut self.regreet_form else {
            return;
        };
        match field {
            RegreetField::SkipSelection => form.values.skip_selection = Some(value),
            RegreetField::GtkDarkTheme => {
                form.values
                    .gtk
                    .get_or_insert_with(Default::default)
                    .application_prefer_dark_theme = Some(value);
            }
            RegreetField::GtkCursorBlink => {
                form.values
                    .gtk
                    .get_or_insert_with(Default::default)
                    .cursor_blink = Some(value);
            }
            _ => {}
        }
        self.render_regreet_draft();
    }

    fn regreet_env_add(&mut self) {
        if let Some(form) = &mut self.regreet_form {
            form.env_rows.push((String::new(), String::new()));
        }
    }

    fn regreet_env_delete(&mut self, index: usize) {
        if let Some(form) = &mut self.regreet_form
            && index < form.env_rows.len()
        {
            form.env_rows.remove(index);
        }
        self.render_regreet_draft();
    }

    fn update_regreet_env_row(&mut self, index: usize, key: bool, value: &str) {
        if let Some(form) = &mut self.regreet_form
            && let Some(row) = form.env_rows.get_mut(index)
        {
            if key {
                row.0 = value.to_owned();
            } else {
                row.1 = value.to_owned();
            }
        }
        self.render_regreet_draft();
    }

    fn render_regreet_draft(&mut self) {
        if self.in_raw_commit {
            return;
        }
        let Some(form) = &mut self.regreet_form else {
            return;
        };
        if !form.raw_error {
            form.error = None;
        }
        self.mark_draft_render_pending(Component::Regreet);
    }

    fn commit_regreet_raw(&mut self) {
        let entries: Vec<(String, RegreetField, String)> = {
            let Some(form) = self.regreet_form.as_mut() else {
                return;
            };
            form.error = None;
            form.raw_error = false;
            let dirty = std::mem::take(&mut form.raw_dirty);
            dirty
                .into_iter()
                .filter_map(|key| {
                    form.raw
                        .get(&key)
                        .map(|(field, value)| (key, *field, value.clone()))
                })
                .collect()
        };
        self.in_raw_commit = true;
        let mut first_error = None;
        let mut failed = BTreeSet::new();
        for (key, field, value) in entries {
            if let Some(form) = &mut self.regreet_form {
                form.error = None;
            }
            self.apply_regreet_text_now(field, &value);
            record_raw_failure(
                self.regreet_form
                    .as_ref()
                    .and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed,
                key,
            );
        }
        self.in_raw_commit = false;
        if let Some(form) = &mut self.regreet_form {
            form.raw_dirty.extend(failed);
            form.error = first_error;
            form.raw_error = form.error.is_some();
        }
    }

    fn flush_regreet_draft(&mut self, clear_error: bool) {
        self.commit_regreet_raw();
        self.draft_render_pending.remove(&Component::Regreet);
        self.validation_cache.remove(&Component::Regreet);
        *self
            .draft_render_count
            .entry(Component::Regreet)
            .or_default() += 1;
        if let Some(form) = &mut self.regreet_form {
            let env: BTreeMap<String, String> = form
                .env_rows
                .iter()
                .filter(|(key, _)| !key.is_empty())
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            form.values.env = (!env.is_empty()).then_some(env);
        }
        let result = {
            let Some(form) = &mut self.regreet_form else {
                return;
            };
            let RegreetForm {
                baseline,
                values,
                render_cache,
                ..
            } = form;
            regreet::apply::apply_cached(baseline, render_cache, values)
        };
        match result {
            Ok(draft) => {
                if let Some(form) = &mut self.regreet_form
                    && clear_error
                    && !form.raw_error
                {
                    form.error = None;
                }
                if let Some(editor) = self.editors.get_mut(&Component::Regreet) {
                    editor.draft = draft.into_bytes();
                    editor.dirty = editor.draft != editor.original;
                    editor.notice = None;
                }
            }
            Err(error) => {
                if let Some(form) = &mut self.regreet_form {
                    form.error = Some(error.to_string());
                    form.raw_error = !form.raw.is_empty();
                }
            }
        }
    }

    fn rebuild_veila_form(&mut self) {
        self.draft_render_pending.remove(&Component::Veila);
        let Some(editor) = self.editors.get(&Component::Veila) else {
            self.veila_form = None;
            return;
        };
        let source = String::from_utf8(editor.draft.clone());
        let (baseline, error) = match source {
            Ok(source) => match VeilaConfig::parse(source) {
                Ok(baseline) => (baseline, None),
                Err(error) => (
                    VeilaConfig::parse("").expect("empty Veila config parses"),
                    Some(error.to_string()),
                ),
            },
            Err(_) => (
                VeilaConfig::parse("").expect("empty Veila config parses"),
                Some("Veila config is not UTF-8".to_owned()),
            ),
        };
        let values = baseline.values().clone();
        let json = serde_json::to_value(&values).unwrap_or(JsonValue::Null);
        let render_cache = TomlRenderCache::from_values(&values).unwrap_or_default();
        self.veila_form = Some(VeilaForm {
            values,
            baseline,
            json,
            render_cache,
            error,
            json_dirty: false,
        });
        *self.form_cache_builds.entry(Component::Veila).or_default() += 1;
    }

    fn update_veila_text(&mut self, field: VeilaField, value: &str) {
        if self.update_veila_path_text(field, value) {
            return;
        }
        let Some(form) = &mut self.veila_form else {
            return;
        };
        let VeilaForm {
            values,
            error,
            json,
            json_dirty,
            ..
        } = form;
        let option = (!value.is_empty()).then(|| value.to_owned());
        match field {
            VeilaField::Theme => values.theme = option,
            VeilaField::LockAcquireTimeout => {
                let parsed = parsed_value!(
                    error,
                    parse_optional_u64,
                    value,
                    "lock.acquire-timeout-seconds"
                );
                values
                    .lock
                    .get_or_insert_with(Default::default)
                    .acquire_timeout_seconds = parsed;
            }
            VeilaField::LockAutoReloadDebounce => {
                let parsed = parsed_value!(
                    error,
                    parse_optional_u64,
                    value,
                    "lock.auto-reload-debounce-ms"
                );
                values
                    .lock
                    .get_or_insert_with(Default::default)
                    .auto_reload_debounce_ms = parsed;
            }
            VeilaField::LockLogFilePath => {
                values
                    .lock
                    .get_or_insert_with(Default::default)
                    .log_file_path = option;
            }
            VeilaField::LockAuthBackoffBase => {
                let parsed = parsed_value!(
                    error,
                    parse_optional_u64,
                    value,
                    "lock.auth-backoff-base-ms"
                );
                values
                    .lock
                    .get_or_insert_with(Default::default)
                    .auth_backoff_base_ms = parsed;
            }
            VeilaField::LockAuthBackoffMax => {
                let parsed = parsed_value!(
                    error,
                    parse_optional_u64,
                    value,
                    "lock.auth-backoff-max-seconds"
                );
                values
                    .lock
                    .get_or_insert_with(Default::default)
                    .auth_backoff_max_seconds = parsed;
            }
            VeilaField::LockScreenOffSeconds => {
                let parsed =
                    parsed_value!(error, parse_optional_u64, value, "lock.screen-off-seconds");
                values
                    .lock
                    .get_or_insert_with(Default::default)
                    .screen_off_seconds = parsed;
            }
            VeilaField::LockSuspendSeconds => {
                let parsed =
                    parsed_value!(error, parse_optional_u64, value, "lock.suspend-seconds");
                values
                    .lock
                    .get_or_insert_with(Default::default)
                    .suspend_seconds = parsed;
            }
            VeilaField::LockAvatarPath => {
                values.lock.get_or_insert_with(Default::default).avatar_path = option;
            }
            VeilaField::IdleLockAfterSeconds => {
                let parsed =
                    parsed_value!(error, parse_optional_u64, value, "idle.lock-after-seconds");
                values
                    .idle
                    .get_or_insert_with(Default::default)
                    .lock_after_seconds = parsed;
            }
            VeilaField::BatteryRefreshSeconds => {
                let parsed =
                    parsed_value!(error, parse_optional_u64, value, "battery.refresh-seconds");
                values
                    .battery
                    .get_or_insert_with(Default::default)
                    .refresh_seconds = parsed;
            }
            VeilaField::FingerprintMaxFailed => {
                let parsed = parsed_value!(
                    error,
                    parse_optional_u64,
                    value,
                    "fingerprint.max-failed-attempts"
                );
                values
                    .fingerprint
                    .get_or_insert_with(Default::default)
                    .max_failed_attempts = parsed;
            }
            VeilaField::WeatherLocation => {
                values.weather.get_or_insert_with(Default::default).location = option;
            }
            VeilaField::WeatherLatitude => {
                let parsed = parsed_value!(error, parse_optional_i32, value, "weather.latitude");
                values.weather.get_or_insert_with(Default::default).latitude = parsed;
            }
            VeilaField::WeatherLongitude => {
                let parsed = parsed_value!(error, parse_optional_i32, value, "weather.longitude");
                values
                    .weather
                    .get_or_insert_with(Default::default)
                    .longitude = parsed;
            }
            VeilaField::WeatherRefreshMinutes => {
                let parsed =
                    parsed_value!(error, parse_optional_u64, value, "weather.refresh-minutes");
                values
                    .weather
                    .get_or_insert_with(Default::default)
                    .refresh_minutes = parsed;
            }
            VeilaField::WeatherUnit => {
                if let Some(unit) = option.as_deref()
                    && let Err(message) =
                        validate_veila_choice("weather.unit", unit, VEILA_WEATHER_UNITS)
                {
                    *error = Some(message);
                    return;
                }
                values.weather.get_or_insert_with(Default::default).unit = option;
            }
            VeilaField::LockAutoReload
            | VeilaField::LockLogToFile
            | VeilaField::LockHideCursor
            | VeilaField::LockAllowEmptyPassword
            | VeilaField::LockPowerOffSecondary
            | VeilaField::LockSuspendOnlyOnBattery
            | VeilaField::LockSkipSuspendWhileMedia
            | VeilaField::IdleEnabled
            | VeilaField::IdleLockBeforeSleep
            | VeilaField::BatteryEnabled
            | VeilaField::FingerprintEnabled
            | VeilaField::WeatherEnabled => {}
            _ => {}
        }
        mirror_veila_text_json(field, values, json);
        *json_dirty = false;
        self.render_veila_draft();
    }

    fn update_veila_bool(&mut self, field: VeilaField, value: bool) {
        if self.update_veila_path_bool(field, value) {
            return;
        }
        let Some(form) = &mut self.veila_form else {
            return;
        };
        match field {
            VeilaField::LockAutoReload => {
                form.values
                    .lock
                    .get_or_insert_with(Default::default)
                    .auto_reload_config = Some(value);
            }
            VeilaField::LockLogToFile => {
                form.values
                    .lock
                    .get_or_insert_with(Default::default)
                    .log_to_file = Some(value);
            }
            VeilaField::LockHideCursor => {
                form.values
                    .lock
                    .get_or_insert_with(Default::default)
                    .hide_cursor = Some(value);
            }
            VeilaField::LockAllowEmptyPassword => {
                form.values
                    .lock
                    .get_or_insert_with(Default::default)
                    .allow_empty_password = Some(value);
            }
            VeilaField::LockPowerOffSecondary => {
                form.values
                    .lock
                    .get_or_insert_with(Default::default)
                    .power_off_secondary_outputs = Some(value);
            }
            VeilaField::LockSuspendOnlyOnBattery => {
                form.values
                    .lock
                    .get_or_insert_with(Default::default)
                    .suspend_only_on_battery = Some(value);
            }
            VeilaField::LockSkipSuspendWhileMedia => {
                form.values
                    .lock
                    .get_or_insert_with(Default::default)
                    .skip_suspend_while_media_playing = Some(value);
            }
            VeilaField::IdleEnabled => {
                form.values
                    .idle
                    .get_or_insert_with(Default::default)
                    .enabled = Some(value);
            }
            VeilaField::IdleLockBeforeSleep => {
                form.values
                    .idle
                    .get_or_insert_with(Default::default)
                    .lock_before_sleep = Some(value);
            }
            VeilaField::BatteryEnabled => {
                form.values
                    .battery
                    .get_or_insert_with(Default::default)
                    .enabled = Some(value);
            }
            VeilaField::FingerprintEnabled => {
                form.values
                    .fingerprint
                    .get_or_insert_with(Default::default)
                    .enabled = Some(value);
            }
            VeilaField::WeatherEnabled => {
                form.values
                    .weather
                    .get_or_insert_with(Default::default)
                    .enabled = Some(value);
            }
            _ => {}
        }
        let VeilaForm {
            values,
            json,
            json_dirty,
            ..
        } = form;
        mirror_veila_bool_json(field, values, json);
        *json_dirty = false;
        self.render_veila_draft();
    }

    fn update_veila_path_text(&mut self, field: VeilaField, value: &str) -> bool {
        let optional_text = || (!value.is_empty()).then(|| JsonValue::String(value.to_owned()));
        let parsed_number = |kind: &str| -> Result<Option<JsonValue>, String> {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            let number = match kind {
                "u8" => trimmed.parse::<u8>().ok().map(JsonValue::from),
                "u16" => trimmed.parse::<u16>().ok().map(JsonValue::from),
                "u64" => trimmed.parse::<u64>().ok().map(JsonValue::from),
                "i16" => trimmed.parse::<i16>().ok().map(JsonValue::from),
                _ => None,
            };
            number
                .map(Some)
                .ok_or_else(|| format!("Veila value needs a valid {kind} number"))
        };
        let parsed_color = |value: &str| -> Result<Option<JsonValue>, String> {
            if value.trim().is_empty() {
                return Ok(None);
            }
            let color = Color::parse_text(value)
                .map_err(|error| format!("invalid Veila color: {error}"))?;
            serde_json::to_value(color)
                .map(Some)
                .map_err(|error| format!("cannot serialize Veila color: {error}"))
        };
        let parsed: Result<(VeilaEditTarget, Option<JsonValue>), String> = match field {
            VeilaField::PathText(path) => {
                if is_veila_color_path(path) {
                    parsed_color(value).map(|json| (VeilaEditTarget::Path(path), json))
                } else {
                    Ok((VeilaEditTarget::Path(path), optional_text()))
                }
            }
            VeilaField::PathChoice(path) => {
                if let Some(allowed) = veila_path_choices(path)
                    && let Err(message) = validate_veila_choice(path, value, allowed)
                {
                    Err(message)
                } else {
                    Ok((
                        VeilaEditTarget::Path(path),
                        Some(JsonValue::String(value.to_owned())),
                    ))
                }
            }
            VeilaField::PathU8(path) => {
                parsed_number("u8").map(|value| (VeilaEditTarget::Path(path), value))
            }
            VeilaField::PathU16(path) => {
                parsed_number("u16").map(|value| (VeilaEditTarget::Path(path), value))
            }
            VeilaField::PathU64(path) => {
                parsed_number("u64").map(|value| (VeilaEditTarget::Path(path), value))
            }
            VeilaField::PathI16(path) => {
                parsed_number("i16").map(|value| (VeilaEditTarget::Path(path), value))
            }
            VeilaField::RowText(base, index, field_name) => {
                let target = VeilaEditTarget::Row(base, index, field_name);
                let path = veila_row_path(base, index, field_name);
                if is_veila_color_path(&path) {
                    parsed_color(value).map(|json_value| (target, json_value))
                } else {
                    let json_value = if field_name.is_empty() {
                        Some(JsonValue::String(value.to_owned()))
                    } else {
                        optional_text()
                    };
                    Ok((target, json_value))
                }
            }
            VeilaField::RowChoice(base, index, field_name) => {
                if let Some(allowed) = veila_row_choices(field_name)
                    && let Err(message) = validate_veila_choice(field_name, value, allowed)
                {
                    Err(message)
                } else {
                    Ok((
                        VeilaEditTarget::Row(base, index, field_name),
                        Some(JsonValue::String(value.to_owned())),
                    ))
                }
            }
            VeilaField::RowU8(base, index, field_name) => parsed_number("u8")
                .map(|value| (VeilaEditTarget::Row(base, index, field_name), value)),
            VeilaField::RowU16(base, index, field_name) => parsed_number("u16")
                .map(|value| (VeilaEditTarget::Row(base, index, field_name), value)),
            VeilaField::RowI16(base, index, field_name) => parsed_number("i16")
                .map(|value| (VeilaEditTarget::Row(base, index, field_name), value)),
            _ => return false,
        };
        let (target, json_value) = match parsed {
            Ok(parsed) => parsed,
            Err(message) => {
                if let Some(form) = &mut self.veila_form {
                    form.error = Some(message);
                }
                return true;
            }
        };
        match target {
            VeilaEditTarget::Path(path) => self.set_veila_path_value(path, json_value),
            VeilaEditTarget::Row(base, index, field_name) => {
                self.set_veila_row_value(base, index, field_name, json_value);
            }
        }
        true
    }

    fn update_veila_path_bool(&mut self, field: VeilaField, value: bool) -> bool {
        let json_value = Some(JsonValue::Bool(value));
        match field {
            VeilaField::PathBool(path) => self.set_veila_path_value(path, json_value),
            VeilaField::RowBool(base, index, field_name) => {
                self.set_veila_row_value(base, index, field_name, json_value);
            }
            _ => return false,
        }
        true
    }

    fn set_veila_path_value(&mut self, path: &'static str, value: Option<JsonValue>) {
        if let Some(form) = &mut self.veila_form {
            let _ = json_set_static(&mut form.json, path, value);
            form.json_dirty = true;
        }
        self.render_veila_draft();
    }

    fn set_veila_row_value(
        &mut self,
        base: &'static str,
        index: usize,
        field_name: &'static str,
        value: Option<JsonValue>,
    ) {
        if let Some(form) = &mut self.veila_form {
            let _ = json_set_row_static(&mut form.json, base, index, field_name, value);
            form.json_dirty = true;
        }
        self.render_veila_draft();
    }

    fn mutate_veila_values(&mut self, mutate: impl FnOnce(&mut JsonValue)) {
        let updated = {
            let Some(form) = &mut self.veila_form else {
                return;
            };
            let previous = form.json.clone();
            mutate(&mut form.json);
            prune_json(&mut form.json);
            match serde_json::from_value::<VeilaValues>(form.json.clone()) {
                Ok(values) => values,
                Err(error) => {
                    form.json = previous;
                    form.error = Some(format!("invalid Veila value: {error}"));
                    return;
                }
            }
        };
        if let Some(form) = &mut self.veila_form {
            form.values = updated;
            form.json_dirty = false;
        }
        self.render_veila_draft();
    }

    fn veila_list_add(&mut self, kind: VeilaListKind) {
        self.mutate_veila_values(|root| {
            if let Some(items) = json_array_mut_static(root, kind.path()) {
                items.push(kind.default_item());
            }
        });
    }

    fn veila_list_delete(&mut self, kind: VeilaListKind, index: usize) {
        self.mutate_veila_values(|root| {
            if let Some(items) = json_array_mut_static(root, kind.path())
                && index < items.len()
            {
                items.remove(index);
            }
        });
    }

    fn render_veila_draft(&mut self) {
        let Some(form) = &mut self.veila_form else {
            return;
        };
        form.error = None;
        self.mark_draft_render_pending(Component::Veila);
    }

    fn flush_veila_draft(&mut self, clear_error: bool) {
        self.draft_render_pending.remove(&Component::Veila);
        self.validation_cache.remove(&Component::Veila);
        *self.draft_render_count.entry(Component::Veila).or_default() += 1;
        let result = {
            let Some(form) = &mut self.veila_form else {
                return;
            };
            if form.json_dirty {
                match serde_json::from_value::<VeilaValues>(form.json.clone()) {
                    Ok(values) => {
                        form.values = values;
                        form.json_dirty = false;
                    }
                    Err(error) => {
                        form.error = Some(format!("invalid Veila value: {error}"));
                        return;
                    }
                }
            }
            let VeilaForm {
                baseline,
                values,
                render_cache,
                ..
            } = form;
            veila::apply::apply_cached(baseline, render_cache, values)
        };
        match result {
            Ok(draft) => {
                if let Some(form) = &mut self.veila_form
                    && clear_error
                {
                    form.error = None;
                }
                if let Some(editor) = self.editors.get_mut(&Component::Veila) {
                    editor.draft = draft.into_bytes();
                    editor.dirty = editor.draft != editor.original;
                    editor.notice = None;
                }
            }
            Err(error) => {
                if let Some(form) = &mut self.veila_form {
                    form.error = Some(error.to_string());
                }
            }
        }
    }

    fn rebuild_stasis_form(&mut self) {
        self.draft_render_pending.remove(&Component::Stasis);
        let Some(editor) = self.editors.get(&Component::Stasis) else {
            self.stasis_form = None;
            return;
        };
        let source = String::from_utf8(editor.draft.clone());
        let (baseline, values, error) = match source {
            Ok(source) => match StasisConfig::parse(source) {
                Ok(baseline) => {
                    let values = baseline.values().clone();
                    (Some(baseline), values, None)
                }
                Err(error) => (None, StasisValues::default(), Some(error.to_string())),
            },
            Err(_) => (
                None,
                StasisValues::default(),
                Some("Stasis config is not UTF-8".to_owned()),
            ),
        };
        let selected_profile = self
            .stasis_form
            .as_ref()
            .and_then(|form| form.selected_profile.clone())
            .filter(|name| values.profiles.contains_key(name));
        let profile_name = selected_profile.clone().unwrap_or_default();
        self.stasis_form = Some(StasisForm {
            values,
            baseline,
            selected_profile,
            profile_name,
            error,
        });
    }

    fn stasis_selected_profile_mut(form: &mut StasisForm) -> Option<&mut StasisProfile> {
        let name = form.selected_profile.clone()?;
        form.values.profiles.get_mut(&name)
    }

    fn update_stasis_text(&mut self, field: StasisField, value: &str) {
        let result = if let Some(form) = &mut self.stasis_form {
            Self::update_stasis_defaults_text(&mut form.values.default, field, value)
        } else {
            Ok(())
        };
        if let Err(message) = result {
            if let Some(form) = &mut self.stasis_form {
                form.error = Some(message);
            }
            return;
        }
        self.render_stasis_draft();
    }

    fn update_stasis_defaults_text(
        defaults: &mut StasisDefaults,
        field: StasisField,
        value: &str,
    ) -> Result<(), String> {
        let option = (!value.is_empty()).then(|| value.to_owned());
        match field {
            StasisField::PreSuspendCommand => defaults.pre_suspend_command = option,
            StasisField::PrepareSleepCommand => defaults.prepare_sleep_command = option,
            StasisField::DebounceSeconds => {
                defaults.debounce_seconds = parse_optional_u64(value, "debounce_seconds")?;
            }
            StasisField::LidCloseAction => defaults.lid_close_action = option,
            StasisField::LidOpenAction => defaults.lid_open_action = option,
            StasisField::NotificationIcon => defaults.notification_icon = option,
            StasisField::LowPowerTimeout => {
                defaults.low_power_when_idle_timeout =
                    parse_optional_u64(value, "low_power_when_idle_timeout")?;
            }
            _ => {}
        }
        Ok(())
    }

    fn update_stasis_bool(&mut self, field: StasisField, value: bool) {
        if let Some(form) = &mut self.stasis_form {
            Self::update_stasis_defaults_bool(&mut form.values.default, field, value);
        }
        self.render_stasis_draft();
    }

    fn update_stasis_defaults_bool(defaults: &mut StasisDefaults, field: StasisField, value: bool) {
        match field {
            StasisField::EnableLoginctlIntegration => {
                defaults.enable_loginctl_integration = Some(value);
            }
            StasisField::EnableDbusInhibit => defaults.enable_dbus_inhibit = Some(value),
            StasisField::MonitorGamepad => defaults.monitor_gamepad = Some(value),
            StasisField::MonitorGames => defaults.monitor_games = Some(value),
            StasisField::PauseOnLidClose => defaults.pause_on_lid_close = Some(value),
            StasisField::MonitorMedia => defaults.monitor_media = Some(value),
            StasisField::IgnoreRemoteMedia => defaults.ignore_remote_media = Some(value),
            StasisField::NotifyOnUnpause => defaults.notify_on_unpause = Some(value),
            StasisField::NotifyBeforeAction => defaults.notify_before_action = Some(value),
            StasisField::LowPowerWhenIdle => defaults.low_power_when_idle = Some(value),
            _ => {}
        }
    }

    fn stasis_list_add(&mut self, kind: StasisListKind) {
        if let Some(form) = &mut self.stasis_form {
            Self::stasis_defaults_list_add(&mut form.values.default, kind);
        }
        self.render_stasis_draft();
    }

    fn stasis_defaults_list_add(defaults: &mut StasisDefaults, kind: StasisListKind) {
        kind.items_mut(defaults)
            .get_or_insert_with(Vec::new)
            .push(StasisPattern::Literal(String::new()));
    }

    fn stasis_list_delete(&mut self, kind: StasisListKind, index: usize) {
        if let Some(form) = &mut self.stasis_form {
            Self::stasis_defaults_list_delete(&mut form.values.default, kind, index);
        }
        self.render_stasis_draft();
    }

    fn stasis_defaults_list_delete(
        defaults: &mut StasisDefaults,
        kind: StasisListKind,
        index: usize,
    ) {
        if let Some(items) = kind.items_mut(defaults).as_mut()
            && index < items.len()
        {
            items.remove(index);
        }
    }

    fn update_stasis_list_text(&mut self, kind: StasisListKind, index: usize, value: &str) {
        if let Some(form) = &mut self.stasis_form {
            Self::update_stasis_defaults_list_text(&mut form.values.default, kind, index, value);
        }
        self.render_stasis_draft();
    }

    fn update_stasis_defaults_list_text(
        defaults: &mut StasisDefaults,
        kind: StasisListKind,
        index: usize,
        value: &str,
    ) {
        if let Some(items) = kind.items_mut(defaults).as_mut()
            && let Some(slot) = items.get_mut(index)
        {
            *slot = StasisPattern::parse_text(value);
        }
    }

    fn stasis_action_add(&mut self, scope: StasisActionScope) {
        if let Some(form) = &mut self.stasis_form {
            Self::stasis_defaults_action_add(&mut form.values.default, scope);
        }
        self.render_stasis_draft();
    }

    fn stasis_defaults_action_add(defaults: &mut StasisDefaults, scope: StasisActionScope) {
        let actions = scope.actions_mut_or_insert(defaults);
        let mut name = "custom_action".to_owned();
        let mut suffix = 2u32;
        while actions.iter().any(|action| action.name == name) {
            name = format!("custom_action_{suffix}");
            suffix += 1;
        }
        actions.push(StasisAction {
            name,
            timeout: Some(0),
            ..StasisAction::default()
        });
    }

    fn stasis_action_delete(&mut self, scope: StasisActionScope, index: usize) {
        if let Some(form) = &mut self.stasis_form {
            Self::stasis_defaults_action_delete(&mut form.values.default, scope, index);
        }
        self.render_stasis_draft();
    }

    fn stasis_defaults_action_delete(
        defaults: &mut StasisDefaults,
        scope: StasisActionScope,
        index: usize,
    ) {
        if let Some(actions) = scope.actions_mut(defaults)
            && index < actions.len()
        {
            actions.remove(index);
        }
    }

    fn update_stasis_action_text(
        &mut self,
        scope: StasisActionScope,
        index: usize,
        field: StasisActionField,
        value: &str,
    ) {
        let result = if let Some(form) = &mut self.stasis_form {
            Self::update_stasis_defaults_action_text(
                &mut form.values.default,
                scope,
                index,
                field,
                value,
            )
        } else {
            Ok(())
        };
        if let Err(message) = result {
            if let Some(form) = &mut self.stasis_form {
                form.error = Some(message);
            }
            return;
        }
        self.render_stasis_draft();
    }

    fn update_stasis_defaults_action_text(
        defaults: &mut StasisDefaults,
        scope: StasisActionScope,
        index: usize,
        field: StasisActionField,
        value: &str,
    ) -> Result<(), String> {
        let Some(actions) = scope.actions_mut(defaults) else {
            return Ok(());
        };
        if field == StasisActionField::Name {
            let name = value.trim();
            if value
                .chars()
                .any(|character| character.is_control() || character == ':')
                || !valid_action_name(name)
            {
                return Err(format!("invalid action name: {name}"));
            }
            if actions
                .iter()
                .enumerate()
                .any(|(other, action)| other != index && action.name == name)
            {
                return Err(format!("duplicate action name: {name}"));
            }
        }
        if let Some(action) = actions.get_mut(index) {
            let text = || {
                let trimmed = value.trim();
                (!trimmed.is_empty()).then(|| trimmed.to_owned())
            };
            match field {
                StasisActionField::Name => {
                    action.name = value.trim().to_owned();
                }
                StasisActionField::Timeout => {
                    action.timeout = parse_optional_u64(value, "action.timeout")?;
                }
                StasisActionField::Command => action.command = text(),
                StasisActionField::ResumeCommand => action.resume_command = text(),
                StasisActionField::Notification => action.notification = text(),
                StasisActionField::NotificationIcon => action.notification_icon = text(),
                StasisActionField::NotifySecondsBefore => {
                    action.notify_seconds_before =
                        parse_optional_u64(value, "action.notify_seconds_before")?;
                }
            }
        }
        Ok(())
    }

    fn stasis_profile_add(&mut self) {
        if let Some(form) = &mut self.stasis_form {
            let mut name = "profile".to_owned();
            let mut suffix = 2u32;
            while form.values.profiles.contains_key(&name) {
                name = format!("profile_{suffix}");
                suffix += 1;
            }
            form.values.profiles.insert(
                name.clone(),
                StasisProfile {
                    mode: Some("overlay".to_owned()),
                    values: StasisDefaults::default(),
                },
            );
            form.selected_profile = Some(name.clone());
            form.profile_name = name;
        }
        self.render_stasis_draft();
    }

    fn stasis_profile_delete(&mut self, name: &str) {
        if let Some(form) = &mut self.stasis_form
            && form.values.profiles.remove(name).is_some()
        {
            if form.selected_profile.as_deref() == Some(name) {
                form.selected_profile = form.values.profiles.keys().next().cloned();
            }
            form.profile_name = form.selected_profile.clone().unwrap_or_default();
        }
        self.render_stasis_draft();
    }

    fn stasis_profile_select(&mut self, name: &str) {
        if let Some(form) = &mut self.stasis_form
            && form.values.profiles.contains_key(name)
        {
            form.selected_profile = Some(name.to_owned());
            form.profile_name = name.to_owned();
        }
    }

    fn update_stasis_profile_name(&mut self, value: &str) {
        if let Some(form) = &mut self.stasis_form {
            form.profile_name = value.to_owned();
        }
    }

    fn stasis_profile_rename(&mut self) {
        let Some(form) = &mut self.stasis_form else {
            return;
        };
        let Some(old) = form.selected_profile.clone() else {
            return;
        };
        let name = form.profile_name.trim().to_owned();
        if form
            .profile_name
            .chars()
            .any(|character| character.is_control() || character == ':')
            || !valid_profile_name(&name)
        {
            form.error = Some(format!("invalid profile name: {name}"));
            return;
        }
        if name != old && form.values.profiles.contains_key(&name) {
            form.error = Some(format!("duplicate profile name: {name}"));
            return;
        }
        if name != old {
            let Some(profile) = form.values.profiles.remove(&old) else {
                return;
            };
            form.values.profiles.insert(name.clone(), profile);
            form.selected_profile = Some(name.clone());
        }
        form.profile_name = name;
        self.render_stasis_draft();
    }

    fn stasis_profile_mode(&mut self, value: &str) {
        if let Some(form) = &mut self.stasis_form
            && let Some(profile) = Self::stasis_selected_profile_mut(form)
        {
            let mode = value.trim().to_ascii_lowercase();
            if matches!(mode.as_str(), "overlay" | "fresh") {
                profile.mode = Some(mode);
            }
        }
        self.render_stasis_draft();
    }

    fn update_stasis_profile_text(&mut self, field: StasisField, value: &str) {
        let result = if let Some(form) = &mut self.stasis_form
            && let Some(profile) = Self::stasis_selected_profile_mut(form)
        {
            Self::update_stasis_defaults_text(&mut profile.values, field, value)
        } else {
            Ok(())
        };
        if let Err(message) = result {
            if let Some(form) = &mut self.stasis_form {
                form.error = Some(message);
            }
            return;
        }
        self.render_stasis_draft();
    }

    fn update_stasis_profile_bool(&mut self, field: StasisField, value: bool) {
        if let Some(form) = &mut self.stasis_form
            && let Some(profile) = Self::stasis_selected_profile_mut(form)
        {
            Self::update_stasis_defaults_bool(&mut profile.values, field, value);
        }
        self.render_stasis_draft();
    }

    fn stasis_profile_list_add(&mut self, kind: StasisListKind) {
        if let Some(form) = &mut self.stasis_form
            && let Some(profile) = Self::stasis_selected_profile_mut(form)
        {
            Self::stasis_defaults_list_add(&mut profile.values, kind);
        }
        self.render_stasis_draft();
    }

    fn stasis_profile_list_delete(&mut self, kind: StasisListKind, index: usize) {
        if let Some(form) = &mut self.stasis_form
            && let Some(profile) = Self::stasis_selected_profile_mut(form)
        {
            Self::stasis_defaults_list_delete(&mut profile.values, kind, index);
        }
        self.render_stasis_draft();
    }

    fn update_stasis_profile_list_text(&mut self, kind: StasisListKind, index: usize, value: &str) {
        if let Some(form) = &mut self.stasis_form
            && let Some(profile) = Self::stasis_selected_profile_mut(form)
        {
            Self::update_stasis_defaults_list_text(&mut profile.values, kind, index, value);
        }
        self.render_stasis_draft();
    }

    fn stasis_profile_action_add(&mut self, scope: StasisActionScope) {
        if let Some(form) = &mut self.stasis_form
            && let Some(profile) = Self::stasis_selected_profile_mut(form)
        {
            Self::stasis_defaults_action_add(&mut profile.values, scope);
        }
        self.render_stasis_draft();
    }

    fn stasis_profile_action_delete(&mut self, scope: StasisActionScope, index: usize) {
        if let Some(form) = &mut self.stasis_form
            && let Some(profile) = Self::stasis_selected_profile_mut(form)
        {
            Self::stasis_defaults_action_delete(&mut profile.values, scope, index);
        }
        self.render_stasis_draft();
    }

    fn update_stasis_profile_action_text(
        &mut self,
        scope: StasisActionScope,
        index: usize,
        field: StasisActionField,
        value: &str,
    ) {
        let result = if let Some(form) = &mut self.stasis_form
            && let Some(profile) = Self::stasis_selected_profile_mut(form)
        {
            Self::update_stasis_defaults_action_text(
                &mut profile.values,
                scope,
                index,
                field,
                value,
            )
        } else {
            Ok(())
        };
        if let Err(message) = result {
            if let Some(form) = &mut self.stasis_form {
                form.error = Some(message);
            }
            return;
        }
        self.render_stasis_draft();
    }

    fn render_stasis_draft(&mut self) {
        let Some(form) = &mut self.stasis_form else {
            return;
        };
        if form.baseline.is_none() {
            return;
        }
        form.error = None;
        self.mark_draft_render_pending(Component::Stasis);
    }

    fn flush_stasis_draft(&mut self, clear_error: bool) {
        self.draft_render_pending.remove(&Component::Stasis);
        self.validation_cache.remove(&Component::Stasis);
        *self
            .draft_render_count
            .entry(Component::Stasis)
            .or_default() += 1;
        let result = {
            let Some(form) = &self.stasis_form else {
                return;
            };
            let Some(baseline) = &form.baseline else {
                return;
            };
            stasis::apply::apply(baseline, &form.values)
        };
        match result {
            Ok(draft) => {
                if let Some(form) = &mut self.stasis_form
                    && clear_error
                {
                    form.error = None;
                }
                if let Some(editor) = self.editors.get_mut(&Component::Stasis) {
                    editor.draft = draft.into_bytes();
                    editor.dirty = editor.draft != editor.original;
                    editor.notice = None;
                }
            }
            Err(error) => {
                if let Some(form) = &mut self.stasis_form {
                    form.error = Some(error.to_string());
                }
            }
        }
    }

    fn rebuild_raffi_form(&mut self) {
        self.draft_render_pending.remove(&Component::Raffi);
        let Some(editor) = self.editors.get(&Component::Raffi) else {
            self.raffi_form = None;
            return;
        };
        let source = String::from_utf8(editor.draft.clone());
        let addons = source
            .as_ref()
            .map(|source| {
                raffi::addons::ADDONS
                    .iter()
                    .map(|name| {
                        (
                            (*name).to_owned(),
                            raffi::addons::addon_enabled(source, name),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let (baseline, error) = match source {
            Ok(source) => match RaffiConfig::parse(source) {
                Ok(baseline) => (baseline, None),
                Err(error) => (
                    RaffiConfig::parse("general:\n").expect("empty Raffi config parses"),
                    Some(error.to_string()),
                ),
            },
            Err(_) => (
                RaffiConfig::parse("general:\n").expect("empty Raffi config parses"),
                Some("Raffi config is not UTF-8".to_owned()),
            ),
        };
        self.raffi_form = Some(RaffiForm {
            values: baseline.values().clone(),
            baseline,
            addons,
            error,
        });
    }

    fn update_raffi_text(&mut self, field: RaffiField, value: &str) {
        let Some(form) = &mut self.raffi_form else {
            return;
        };
        let RaffiForm { values, error, .. } = form;
        let option = (!value.is_empty()).then(|| value.to_owned());
        let general = &mut values.general;
        match field {
            RaffiField::Theme => general.theme = option,
            RaffiField::FontFamily => general.font_family = option,
            RaffiField::Launch => general.launch = option,
            RaffiField::SortMode => general.sort_mode = option,
            RaffiField::UiType => general.ui_type = option,
            RaffiField::DefaultScriptShell => general.default_script_shell = option,
            RaffiField::Renderer => general.renderer = option,
            RaffiField::MainViewChips => general.main_view_chips = option,
            RaffiField::ClipboardHistory => general.clipboard_history = option,
            RaffiField::PreviewFontFamily => {
                general
                    .preview
                    .get_or_insert_with(Default::default)
                    .font_family = option;
            }
            RaffiField::PreviewMonoFont => {
                general
                    .preview
                    .get_or_insert_with(Default::default)
                    .mono_font_family = option;
            }
            RaffiField::PreviewFontSize => {
                general
                    .preview
                    .get_or_insert_with(Default::default)
                    .font_size = parsed_value!(
                    error,
                    parse_optional_u64,
                    value,
                    "general.preview.font_size"
                );
            }
            RaffiField::PreviewWidth => {
                general
                    .preview
                    .get_or_insert_with(Default::default)
                    .width_percent = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "general.preview.width_percent"
                );
            }
            RaffiField::ThemeColor(index) => {
                set_theme_color(
                    general.theme_colors.get_or_insert_with(Default::default),
                    index,
                    option,
                );
            }
            RaffiField::MainViewEntries => {
                general
                    .main_view
                    .get_or_insert_with(Default::default)
                    .entries = split_list(value);
            }
            RaffiField::MainViewExclude => {
                general
                    .main_view
                    .get_or_insert_with(Default::default)
                    .exclude = split_list(value);
            }
            RaffiField::Fallbacks => general.fallbacks = split_list(value),
            RaffiField::TerminalClasses => general.terminal_classes = split_list(value),
            RaffiField::PreviewColor(index) => {
                let preview = general.preview.get_or_insert_with(Default::default);
                set_preview_color(
                    preview.colors.get_or_insert_with(Default::default),
                    index,
                    option,
                );
            }
            RaffiField::FontSize => {
                general.font_size = parsed_value!(error, parse_optional_u64, value, "font_size");
            }
            RaffiField::WindowWidth => {
                general.window_width =
                    parsed_value!(error, parse_optional_u64, value, "window_width");
            }
            RaffiField::WindowHeight => {
                general.window_height =
                    parsed_value!(error, parse_optional_u64, value, "window_height");
            }
            RaffiField::Padding => {
                general.padding = parsed_value!(error, parse_optional_u64, value, "padding");
            }
            RaffiField::MaxHistory => {
                general.max_history =
                    parsed_value!(error, parse_optional_u64, value, "max_history");
            }
            RaffiField::Opacity => {
                general.opacity = parsed_value!(error, parse_optional_f64, value, "opacity");
            }
            RaffiField::ShowPreview
            | RaffiField::CloseOnAction
            | RaffiField::RaiseRunning
            | RaffiField::NoIcons
            | RaffiField::Blur
            | RaffiField::ShowTips
            | RaffiField::VimMode => {}
        }
        self.render_raffi_draft();
    }

    fn update_raffi_bool(&mut self, field: RaffiField, value: bool) {
        let Some(form) = &mut self.raffi_form else {
            return;
        };
        let general = &mut form.values.general;
        match field {
            RaffiField::ShowPreview => general.show_preview = Some(value),
            RaffiField::CloseOnAction => general.close_on_action = Some(value),
            RaffiField::RaiseRunning => general.raise_running = Some(value),
            RaffiField::NoIcons => general.no_icons = Some(value),
            RaffiField::Blur => general.blur = Some(value),
            RaffiField::ShowTips => general.show_tips = Some(value),
            RaffiField::VimMode => general.vim_mode = Some(value),
            _ => {}
        }
        self.render_raffi_draft();
    }

    fn toggle_raffi_addon(&mut self, name: &str, enabled: bool) -> Task<Message> {
        if self.is_pending_operation(Component::Raffi) {
            return Task::none();
        }
        self.ensure_editor(Component::Raffi);
        if self.form_error(Component::Raffi).is_some() {
            return Task::none();
        }
        let Some(editor) = self.editors.get(&Component::Raffi) else {
            return Task::none();
        };
        let Ok(source) = String::from_utf8(editor.draft.clone()) else {
            self.set_raffi_error("Raffi config is not UTF-8");
            return Task::none();
        };
        let updated = match raffi::addons::set_addon_enabled(&source, name, enabled) {
            Ok(updated) => updated,
            Err(error) => {
                self.set_raffi_error(&error.to_string());
                return Task::none();
            }
        };
        if let Err(error) = RaffiConfig::parse(updated.as_str()) {
            self.set_raffi_error(&error.to_string());
            return Task::none();
        }
        let previous = self
            .editors
            .get(&Component::Raffi)
            .map(|editor| (editor.draft.clone(), editor.dirty, editor.notice.clone()));
        let toggled = updated.into_bytes();
        if let Some(editor) = self.editors.get_mut(&Component::Raffi) {
            editor.draft = toggled.clone();
            editor.dirty = editor.draft != editor.original;
            editor.notice = None;
        }
        self.rebuild_raffi_form();
        let request = match previous {
            Some((draft, dirty, notice)) => ApplyRequest::RaffiAddon {
                draft,
                toggled,
                dirty,
                notice,
            },
            None => ApplyRequest::User,
        };
        self.start_apply(Component::Raffi, false, request)
    }

    fn set_raffi_error(&mut self, message: &str) {
        if let Some(form) = &mut self.raffi_form {
            form.error = Some(message.to_owned());
        }
    }

    fn raffi_web_add(&mut self) {
        if let Some(form) = &mut self.raffi_form {
            form.values
                .web_searches
                .push(desktop_settings_model::raffi::WebSearch::default());
        }
        self.render_raffi_draft();
    }

    fn raffi_web_delete(&mut self, index: usize) {
        if let Some(form) = &mut self.raffi_form
            && index < form.values.web_searches.len()
        {
            form.values.web_searches.remove(index);
        }
        self.render_raffi_draft();
    }

    fn raffi_web_text(&mut self, index: usize, field: WebSearchField, value: &str) {
        if let Some(form) = &mut self.raffi_form {
            let RaffiForm { values, error, .. } = form;
            let Some(search) = values.web_searches.get_mut(index) else {
                return;
            };
            let text = (!value.is_empty()).then(|| value.to_owned());
            match field {
                WebSearchField::Name => search.name = value.to_owned(),
                WebSearchField::Keyword => search.keyword = value.to_owned(),
                WebSearchField::Url => search.url = value.to_owned(),
                WebSearchField::Icon => search.icon = text,
                WebSearchField::CloseOnAction => {
                    match parse_optional_bool(value, "addons.web_searches.close_on_action") {
                        Ok(parsed) => search.close_on_action = parsed,
                        Err(message) => {
                            *error = Some(message);
                            return;
                        }
                    }
                }
            }
        }
        self.render_raffi_draft();
    }

    fn render_raffi_draft(&mut self) {
        let Some(form) = &mut self.raffi_form else {
            return;
        };
        form.error = None;
        self.mark_draft_render_pending(Component::Raffi);
    }

    fn flush_raffi_draft(&mut self, clear_error: bool) {
        self.draft_render_pending.remove(&Component::Raffi);
        self.validation_cache.remove(&Component::Raffi);
        *self.draft_render_count.entry(Component::Raffi).or_default() += 1;
        let result = {
            let Some(form) = &self.raffi_form else {
                return;
            };
            raffi::apply::apply(&form.baseline, &form.values)
        };
        match result {
            Ok(draft) => {
                if let Some(form) = &mut self.raffi_form
                    && clear_error
                {
                    form.error = None;
                }
                if let Some(editor) = self.editors.get_mut(&Component::Raffi) {
                    editor.draft = draft.into_bytes();
                    editor.dirty = editor.draft != editor.original;
                    editor.notice = None;
                }
            }
            Err(error) => {
                if let Some(form) = &mut self.raffi_form {
                    form.error = Some(error.to_string());
                }
            }
        }
    }

    fn open_awww(&mut self) {
        if self.detection.is_available(Component::Niri) {
            self.ensure_editor(Component::Niri);
            if self.awww_path.is_empty()
                && let Some(image) = self
                    .niri_form
                    .as_ref()
                    .and_then(|form| niri::wallpaper::image(&form.values))
            {
                self.awww_path = image;
            }
        }
    }

    fn next_picker_generation(&mut self) -> u64 {
        self.awww_scan_generation = self.awww_scan_generation.wrapping_add(1);
        self.awww_scan_generation
    }

    fn spawn_picker_scan(
        &mut self,
        generation: u64,
        start: impl FnOnce() -> PathBuf + Send + 'static,
    ) -> Task<Message> {
        let failed = move || Message::AwwwPickerScanned {
            generation,
            directory: None,
            entries: Vec::new(),
            dirs: BTreeSet::new(),
        };
        let fallback = failed();
        self.spawn_job(
            move || match scan_awww_directory(start()) {
                Some((directory, entries, dirs)) => Message::AwwwPickerScanned {
                    generation,
                    directory: Some(directory),
                    entries,
                    dirs,
                },
                None => failed(),
            },
            fallback,
        )
    }

    fn new_picker_state(&mut self, target: PickerTarget) -> PickerState {
        let generation = self.next_picker_generation();
        PickerState {
            target,
            dir: PathBuf::from("/"),
            entries: Vec::new(),
            dirs: BTreeSet::new(),
            generation,
        }
    }

    fn register_picker_window(&mut self, id: window::Id) {
        let state = if let Some(state) = self.awww_pending_pickers.pop_front() {
            state
        } else {
            self.new_picker_state(PickerTarget::Wallpaper)
        };
        self.awww_pickers.insert(id, state);
        self.awww_picker = Some(id);
    }

    fn awww_open_picker(&mut self) -> Task<Message> {
        let state = self.new_picker_state(PickerTarget::Wallpaper);
        let generation = state.generation;
        self.awww_pending_pickers.push_back(state);
        let raw = self.awww_path.clone();
        let scan =
            self.spawn_picker_scan(generation, move || wallpaper_picker_start_directory(&raw));
        let open = self.open_child(WindowKind::AwwwPicker, (540.0, 600.0));
        Task::batch([scan, open])
    }

    fn open_awww_session(&mut self) {
        if self.awww_session_notice.is_some() {
            self.awww_session_notice = None;
        }
    }

    fn awww_session_open_picker(&mut self) -> Task<Message> {
        self.awww_session_error = None;
        let state = self.new_picker_state(PickerTarget::Session);
        let generation = state.generation;
        self.awww_pending_pickers.push_back(state);
        let raw = self.awww_session_path.clone();
        let home = self.home.clone();
        let scan = self.spawn_picker_scan(generation, move || {
            session_picker_start_directory(&raw, home)
        });
        let open = self.open_child(WindowKind::AwwwPicker, (540.0, 600.0));
        Task::batch([scan, open])
    }

    fn awww_enter(&mut self, directory: PathBuf) -> Task<Message> {
        let generation = self.next_picker_generation();
        if let Some(id) = self.awww_picker
            && let Some(state) = self.awww_pickers.get_mut(&id)
        {
            state.generation = generation;
        } else if let Some(state) = self.awww_pending_pickers.back_mut() {
            state.generation = generation;
        } else {
            self.awww_pending_pickers.push_back(PickerState {
                target: PickerTarget::Wallpaper,
                dir: PathBuf::from("/"),
                entries: Vec::new(),
                dirs: BTreeSet::new(),
                generation,
            });
        }
        self.spawn_picker_scan(generation, move || directory)
    }

    fn awww_enter_for_target_target(
        &mut self,
        id: Option<window::Id>,
        directory: PathBuf,
    ) -> Task<Message> {
        let generation = self.next_picker_generation();
        if let Some(id) = id {
            let Some(state) = self.awww_pickers.get_mut(&id) else {
                return Task::none();
            };
            state.generation = generation;
        } else if let Some(state) = self.awww_pending_pickers.back_mut() {
            state.generation = generation;
        } else {
            return Task::none();
        }
        self.spawn_picker_scan(generation, move || directory)
    }

    fn awww_picker_enter(&mut self, id: window::Id, directory: PathBuf) -> Task<Message> {
        self.awww_enter_for_target_target(Some(id), directory)
    }

    fn handle_picker_scanned(
        &mut self,
        generation: u64,
        directory: Option<PathBuf>,
        entries: Vec<PathBuf>,
        dirs: BTreeSet<PathBuf>,
    ) {
        let Some(directory) = directory else {
            return;
        };
        let mut matched = false;
        for state in self.awww_pickers.values_mut() {
            if state.generation == generation {
                state.dir = directory.clone();
                state.entries = entries.clone();
                state.dirs = dirs.clone();
                matched = true;
                break;
            }
        }
        if !matched {
            for state in &mut self.awww_pending_pickers {
                if state.generation == generation {
                    state.dir = directory;
                    state.entries = entries;
                    state.dirs = dirs;
                    break;
                }
            }
        }
    }

    fn finish_picker_pick(&mut self, target: PickerTarget, path: PathBuf) {
        if target == PickerTarget::Session {
            self.awww_session_path = path.display().to_string();
            self.awww_session_error = None;
        } else {
            self.awww_path = path.display().to_string();
            self.awww_error = None;
        }
    }

    fn awww_pick(&mut self, path: PathBuf) -> Task<Message> {
        let Some(id) = self.awww_picker else {
            let target = self
                .awww_pending_pickers
                .pop_front()
                .map_or(PickerTarget::Wallpaper, |state| state.target);
            self.finish_picker_pick(target, path);
            return Task::none();
        };
        let target = self
            .awww_pickers
            .remove(&id)
            .map_or(PickerTarget::Wallpaper, |state| state.target);
        self.awww_picker = self.awww_pickers.keys().next_back().copied();
        self.finish_picker_pick(target, path);
        window::close(id)
    }

    fn awww_picker_pick(&mut self, id: window::Id, path: PathBuf) -> Task<Message> {
        let Some(state) = self.awww_pickers.remove(&id) else {
            return window::close(id);
        };
        if self.awww_picker == Some(id) {
            self.awww_picker = self.awww_pickers.keys().next_back().copied();
        }
        self.finish_picker_pick(state.target, path);
        window::close(id)
    }

    fn apply_awww_session(&mut self) -> Task<Message> {
        if self.is_pending_operation(Component::AwwwSession) || self.has_pending_awww_session() {
            return Task::none();
        }
        self.awww_session_notice = None;
        self.awww_session_error = None;
        let raw_image = PathBuf::from(self.awww_session_path.trim());
        if raw_image.as_os_str().is_empty() {
            self.awww_session_error = Some(self.tr("awww-session-missing-image", &[]));
            return Task::none();
        }
        let image = match wallpaper::resolve_image(&raw_image) {
            Ok(image) => image,
            Err(error) => {
                self.awww_session_error = Some(error);
                return Task::none();
            }
        };
        if !self.detection.is_available(Component::AwwwSession) {
            self.awww_session_error = Some(self.tr("awww-session-not-found", &[]));
            return Task::none();
        }
        self.awww_session_pending = Some(AwwwSessionRequest {
            image,
            resize: self.awww_resize(),
        });
        self.open_confirm(ConfirmKind::ApplyAwwwSession)
    }

    fn begin_awww_session_runtime(
        &mut self,
        id: u64,
        awww: PathBuf,
        image: PathBuf,
        resize: ResizeMode,
    ) -> Task<Message> {
        if !self.detection.is_available(Component::AwwwSession) {
            self.awww_session_notice = None;
            self.awww_session_error = Some(self.tr("awww-session-not-found", &[]));
            return Task::none();
        }
        self.pending_operations.insert(
            Component::AwwwSession,
            PendingOperation {
                id,
                phase: PendingPhase::Runtime,
            },
        );
        let timeout = self.awww_timeout;
        let home = self.home.clone();
        let fallback = Message::AwwwSessionRuntimeFinished {
            id,
            result: Err("wallpaper worker failed".to_owned()),
        };
        self.spawn_job(
            move || {
                let result = wallpaper::set_with_timeout(&awww, &image, resize, timeout)
                    .and_then(|()| {
                        let Some(home) = home.as_deref() else {
                            return Err("HOME is not available".to_owned());
                        };
                        wallpaper::ensure_seed_marker(home)
                            .map(|_| ())
                            .map_err(|error| {
                                format!(
                                    "wallpaper changed, but the awww-session marker could not be created: {error}"
                                )
                            })
                    });
                Message::AwwwSessionRuntimeFinished { id, result }
            },
            fallback,
        )
    }

    fn handle_awww_session_runtime_finished(
        &mut self,
        id: u64,
        result: Result<(), String>,
    ) -> Task<Message> {
        if self
            .pending_operations
            .get(&Component::AwwwSession)
            .is_some_and(|pending| pending.id == id && pending.phase == PendingPhase::Runtime)
        {
            self.pending_operations.remove(&Component::AwwwSession);
        }
        match result {
            Ok(()) => {
                self.awww_session_error = None;
                self.awww_session_notice = Some(self.tr("awww-session-applied", &[]));
            }
            Err(error) => {
                self.awww_session_notice = None;
                self.awww_session_error =
                    Some(self.tr("awww-session-error", &[("error", error.as_str())]));
            }
        }
        Task::none()
    }

    fn apply_awww(&mut self) -> Task<Message> {
        if self.is_pending_operation(Component::Niri) || self.is_pending_operation(Component::Awww)
        {
            return Task::none();
        }
        self.awww_notice = None;
        self.awww_error = None;
        if !self.component_available(Component::Awww) {
            self.awww_error = Some(self.tr("awww-not-found", &[]));
            return Task::none();
        }
        self.clear_pending_awww();
        let raw_image = PathBuf::from(self.awww_path.trim());
        if raw_image.as_os_str().is_empty() {
            self.awww_error = Some(self.tr("awww-missing-image", &[]));
            return Task::none();
        }
        let image = match wallpaper::resolve_image(&raw_image) {
            Ok(image) => image,
            Err(error) => {
                self.awww_error = Some(error);
                return Task::none();
            }
        };
        let Some(awww) = self.detection.awww.clone() else {
            self.awww_error = Some(self.tr("awww-not-found", &[]));
            return Task::none();
        };

        if self.detection.is_available(Component::Niri) {
            self.ensure_editor(Component::Niri);
            if let Some(error) = self
                .editors
                .get(&Component::Niri)
                .and_then(|editor| editor.read_error.clone())
            {
                self.awww_error = Some(error);
                return Task::none();
            }
            let image_text = image.display().to_string();
            let resize = self.awww_resize();
            if let Err(error) = self.prepare_niri_wallpaper_draft(|values| {
                niri::wallpaper::set_image(values, &image_text, resize.as_str())
            }) {
                self.awww_error = Some(error);
                return Task::none();
            }
            return self.start_apply(
                Component::Niri,
                false,
                ApplyRequest::AwwwApply {
                    awww,
                    image,
                    resize,
                },
            );
        }

        let id = self.allocate_operation_id();
        let resize = self.awww_resize();
        self.begin_awww_runtime(id, Component::Awww, false, awww, image, resize)
    }

    fn prepare_niri_wallpaper_draft(
        &mut self,
        mutate: impl FnOnce(&mut NiriValues) -> bool,
    ) -> Result<bool, String> {
        let had_pending = self.draft_render_pending.contains(&Component::Niri);
        if had_pending {
            self.commit_niri_raw();
        }
        if let Some(error) = self.niri_form.as_ref().and_then(|form| form.error.clone()) {
            return Err(error);
        }
        let missing_form_error = self.tr("awww-persist-failed", &[]);
        let changed = match self.niri_form.as_mut() {
            Some(form) => {
                let changed = mutate(&mut form.values);
                if changed {
                    form.raw_spawn.clear();
                    form.raw_dirty_spawn.clear();
                }
                changed
            }
            None => return Err(missing_form_error),
        };
        if !changed && !had_pending {
            return Ok(false);
        }
        let rendered = {
            let Some(form) = self.niri_form.as_ref() else {
                return Ok(changed);
            };
            niri::apply::apply_full(&form.baseline, &form.values)
        };
        let draft = match rendered {
            Ok(draft) => draft,
            Err(error) => {
                let message = error.to_string();
                if let Some(form) = &mut self.niri_form {
                    form.error = Some(message.clone());
                }
                return Err(message);
            }
        };
        self.draft_render_pending.remove(&Component::Niri);
        self.validation_cache.remove(&Component::Niri);
        *self.draft_render_count.entry(Component::Niri).or_default() += 1;
        if let Some(editor) = self.editors.get_mut(&Component::Niri) {
            editor.draft = draft.into_bytes();
            editor.dirty = editor.draft != editor.original;
            editor.notice = None;
        }
        if let Some(form) = &mut self.niri_form {
            form.error = None;
        }
        Ok(changed)
    }

    fn remove_awww(&mut self) -> Task<Message> {
        if self.is_pending_operation(Component::Niri) || self.is_pending_operation(Component::Awww)
        {
            return Task::none();
        }
        self.awww_notice = None;
        self.awww_error = None;
        self.clear_pending_awww();
        if !self.component_available(Component::Awww) {
            self.awww_error = Some(self.tr("awww-not-found", &[]));
            return Task::none();
        }
        self.ensure_editor(Component::Niri);
        if let Some(error) = self
            .editors
            .get(&Component::Niri)
            .and_then(|editor| editor.read_error.clone())
        {
            self.awww_error = Some(error);
            return Task::none();
        }
        match self.prepare_niri_wallpaper_draft(niri::wallpaper::remove_entries) {
            Ok(true) => self.start_apply(Component::Niri, false, ApplyRequest::AwwwRemove),
            Ok(false) => {
                let dirty = self
                    .editors
                    .get(&Component::Niri)
                    .is_some_and(|editor| editor.dirty);
                if dirty {
                    self.start_apply(Component::Niri, false, ApplyRequest::AwwwRemove)
                } else {
                    self.awww_notice = Some(self.tr("awww-nothing-remove", &[]));
                    Task::none()
                }
            }
            Err(error) => {
                self.awww_error = Some(error);
                Task::none()
            }
        }
    }

    fn set_apps_error(&mut self, error: impl Into<String>, origin: AppsErrorOrigin) {
        self.apps_error = Some(error.into());
        self.apps_error_origin = Some(origin);
    }

    fn clear_apps_error(&mut self) {
        self.apps_error = None;
        self.apps_error_origin = None;
    }

    fn open_apps(&mut self) -> Task<Message> {
        self.apps_notice = None;
        self.clear_apps_error();
        self.refresh_apps()
    }

    fn refresh_apps(&mut self) -> Task<Message> {
        if self.apps_load_pending.is_some() {
            return Task::none();
        }
        let id = self.allocate_operation_id();
        self.apps_load_pending = Some(id);
        self.apps_load_revision = self.apps_cache_revision;
        let roots = self.apps_roots.clone();
        let mimeapps = self.paths.as_ref().ok().map(|paths| paths.mimeapps.clone());
        let search = self.apps_search.clone();
        let fallback = Message::AppsLoaded {
            id,
            result: Err("apps discovery worker failed".to_owned()),
        };
        self.spawn_job(
            move || {
                let apps = match roots {
                    Some((home, data_dirs)) => {
                        applications::discover_in(home.as_deref(), &data_dirs)
                    }
                    None => applications::discover(),
                };
                let values = match mimeapps {
                    Some(path) => applications::effective_defaults(&path),
                    None => MimeappsValues::default(),
                };
                let cache = AppsCache::build(apps, values, &search);
                Message::AppsLoaded {
                    id,
                    result: Ok(Box::new(cache)),
                }
            },
            fallback,
        )
    }

    fn handle_apps_loaded(
        &mut self,
        id: u64,
        result: Result<Box<AppsCache>, String>,
    ) -> Task<Message> {
        if self.apps_load_pending != Some(id) {
            return Task::none();
        }
        self.apps_load_pending = None;
        let stale_revision = self.apps_load_revision != self.apps_cache_revision;
        match result {
            Ok(mut cache) => {
                if stale_revision && let Some(current) = self.apps_cache.as_ref() {
                    let values = current.values.clone();
                    cache.refresh_mime(values, &self.apps_search);
                } else {
                    cache.apply_search(&self.apps_search);
                }
                self.apps_cache = Some(*cache);
                self.apps_cache_revision = self.apps_cache_revision.wrapping_add(1);
                self.apps_cache_loads = self.apps_cache_loads.saturating_add(1);
                self.apps_index_builds = self.apps_index_builds.saturating_add(1);
                if self.apps_error_origin == Some(AppsErrorOrigin::Load) {
                    self.clear_apps_error();
                }
            }
            Err(error) => {
                if stale_revision {
                    return self.refresh_apps();
                }
                self.set_apps_error(error, AppsErrorOrigin::Load);
            }
        }
        Task::none()
    }

    fn refresh_apps_mime(&mut self, values: MimeappsValues) {
        let search = self.apps_search.clone();
        if let Some(cache) = self.apps_cache.as_mut() {
            cache.refresh_mime(values, &search);
            self.apps_cache_revision = self.apps_cache_revision.wrapping_add(1);
            self.apps_cache_loads = self.apps_cache_loads.saturating_add(1);
            self.apps_mime_refreshes = self.apps_mime_refreshes.saturating_add(1);
        }
    }

    fn apps_write(
        &mut self,
        mutate: impl FnOnce(&mut MimeappsValues) + Send + 'static,
        notice: Option<String>,
    ) -> Task<Message> {
        if !self.apps_available() {
            self.apps_notice = None;
            self.set_apps_error(
                "Applications are disabled or unavailable.",
                AppsErrorOrigin::Write,
            );
            return Task::none();
        }
        if self.apps_write_pending.is_some() {
            self.apps_notice = None;
            self.set_apps_error(
                "An applications write is already in progress.",
                AppsErrorOrigin::Write,
            );
            return Task::none();
        }
        if self.apps_load_pending.is_some() {
            self.apps_notice = None;
            self.set_apps_error(
                "Wait for applications to finish loading before changing defaults.",
                AppsErrorOrigin::Load,
            );
            return Task::none();
        }
        self.apps_notice = None;
        self.clear_apps_error();
        let path = match &self.paths {
            Ok(paths) => paths.mimeapps.clone(),
            Err(error) => {
                self.set_apps_error(error.to_string(), AppsErrorOrigin::Write);
                return Task::none();
            }
        };
        let id = self.allocate_operation_id();
        self.apps_write_pending = Some(id);
        let mutate_job: Box<dyn FnOnce(&mut MimeappsValues) + Send> = Box::new(mutate);
        let fallback = Message::AppsApplyFinished {
            id,
            notice: notice.clone(),
            result: AppsApplyResult::Failed("apps apply worker failed".to_owned()),
            values: None,
        };
        self.spawn_job(
            move || {
                let (result, values) = run_apps_write_job(&path, mutate_job);
                Message::AppsApplyFinished {
                    id,
                    notice,
                    result,
                    values,
                }
            },
            fallback,
        )
    }

    fn handle_apps_apply_finished(
        &mut self,
        id: u64,
        notice: Option<String>,
        result: AppsApplyResult,
        values: Option<MimeappsValues>,
    ) -> Task<Message> {
        if self.apps_write_pending != Some(id) {
            return Task::none();
        }
        self.apps_write_pending = None;
        match result {
            AppsApplyResult::Applied(_) => {
                self.clear_apps_error();
                self.apps_notice = Some(notice.unwrap_or_else(|| self.tr("apps-applied", &[])));
                self.apps_cache_revision = self.apps_cache_revision.wrapping_add(1);
                if let Some(values) = values {
                    self.refresh_apps_mime(values);
                } else {
                    return self.refresh_apps();
                }
            }
            AppsApplyResult::ExternalChange => {
                self.apps_notice = None;
                self.set_apps_error(self.tr("apps-external-change", &[]), AppsErrorOrigin::Write);
            }
            AppsApplyResult::Failed(error) => {
                self.apps_notice = None;
                self.set_apps_error(error, AppsErrorOrigin::Write);
            }
            AppsApplyResult::NotUtf8 => {
                self.apps_notice = None;
                self.set_apps_error(self.tr("apps-not-utf8", &[]), AppsErrorOrigin::Write);
            }
        }
        Task::none()
    }

    fn apps_set_role(&mut self, index: usize, desktop: &str) -> Task<Message> {
        if let Err(error) = mimeapps::validate_desktop_id(desktop) {
            self.set_apps_error(error, AppsErrorOrigin::Write);
            return Task::none();
        }
        let Some((_, keys)) = ROLES.get(index) else {
            return Task::none();
        };
        let keys: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
        let desktop = desktop.to_owned();
        self.apps_write(
            move |values| {
                for key in &keys {
                    values.defaults.insert(key.clone(), vec![desktop.clone()]);
                }
            },
            None,
        )
    }

    fn apps_reset_role(&mut self, index: usize) -> Task<Message> {
        let Some((_, keys)) = ROLES.get(index) else {
            return Task::none();
        };
        let keys: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
        self.apps_write(
            move |values| {
                for key in &keys {
                    values.defaults.remove(key);
                }
            },
            None,
        )
    }

    fn apps_set_type(&mut self, mime_type: &str, desktop: &str) -> Task<Message> {
        if let Err(error) = mimeapps::validate_mime_type(mime_type) {
            self.set_apps_error(error, AppsErrorOrigin::Write);
            return Task::none();
        }
        if let Err(error) = mimeapps::validate_desktop_id(desktop) {
            self.set_apps_error(error, AppsErrorOrigin::Write);
            return Task::none();
        }
        let undeclared = self.apps_cache.as_ref().is_some_and(|cache| {
            cache
                .index
                .by_id
                .get(desktop)
                .map(|&index| &cache.index.apps[index])
                .is_some_and(|app| !app.mime_types.iter().any(|mime| mime == mime_type))
        });
        let mime_type = mime_type.to_owned();
        let desktop = desktop.to_owned();
        let notice = undeclared.then(|| {
            self.tr(
                "apps-undeclared",
                &[("desktop", desktop.as_str()), ("mime", mime_type.as_str())],
            )
        });
        self.apps_write(
            move |values| {
                values.defaults.insert(mime_type, vec![desktop]);
            },
            notice,
        )
    }

    fn apps_reset_type(&mut self, mime_type: &str) -> Task<Message> {
        let mime_type = mime_type.to_owned();
        self.apps_write(
            move |values| {
                values.defaults.remove(&mime_type);
            },
            None,
        )
    }

    fn update_ashell_text(&mut self, field: AshellField, value: &str) {
        if field.options().is_some() {
            self.apply_ashell_text_now(field, value);
            return;
        }
        if let Some(form) = &mut self.ashell_form {
            let key = ashell_raw_key(field);
            form.raw.insert(key.clone(), (field, value.to_owned()));
            form.raw_dirty.insert(key);
            self.mark_draft_render_pending(Component::Ashell);
        }
    }

    fn apply_ashell_text_now(&mut self, field: AshellField, value: &str) {
        let Some(form) = &mut self.ashell_form else {
            return;
        };
        let AshellForm { values, error, .. } = form;
        let option = (!value.is_empty()).then(|| value.to_owned());
        match field {
            AshellField::Language => values.language = option,
            AshellField::Region => values.region = option,
            AshellField::Position => values.position = option,
            AshellField::Layer => values.layer = option,
            AshellField::LoggingLevel => {
                values.logging.get_or_insert_with(Default::default).level = option;
            }
            AshellField::LoggingTarget => {
                values.logging.get_or_insert_with(Default::default).target = option;
            }
            AshellField::LoggingDirectory => {
                values
                    .logging
                    .get_or_insert_with(Default::default)
                    .directory = option;
            }
            AshellField::OsdTimeout => {
                values.osd.get_or_insert_with(Default::default).timeout =
                    parsed_value!(error, parse_optional_u64, value, "osd.timeout");
            }
            AshellField::UpdatesCheckCommand => {
                values
                    .updates
                    .get_or_insert_with(Default::default)
                    .check_cmd = option;
            }
            AshellField::UpdatesUpdateCommand => {
                values
                    .updates
                    .get_or_insert_with(Default::default)
                    .update_cmd = option;
            }
            AshellField::UpdatesInterval => {
                values.updates.get_or_insert_with(Default::default).interval =
                    parsed_value!(error, parse_optional_u64, value, "updates.interval");
            }
            AshellField::WorkspacesVisibility => {
                values
                    .workspaces
                    .get_or_insert_with(Default::default)
                    .visibility_mode = option;
            }
            AshellField::WorkspacesIndicator => {
                values
                    .workspaces
                    .get_or_insert_with(Default::default)
                    .indicator_format = option;
            }
            AshellField::WorkspacesMax => {
                values
                    .workspaces
                    .get_or_insert_with(Default::default)
                    .max_workspaces = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "workspaces.max_workspaces"
                );
            }
            AshellField::WorkspacesNames => {
                let names = value
                    .split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .collect();
                values
                    .workspaces
                    .get_or_insert_with(Default::default)
                    .workspace_names = Some(names);
            }
            AshellField::WorkspacesInvertScroll => {
                values
                    .workspaces
                    .get_or_insert_with(Default::default)
                    .invert_scroll_direction = option;
            }
            AshellField::WindowTitleMode => {
                values
                    .window_title
                    .get_or_insert_with(Default::default)
                    .mode = option;
            }
            AshellField::WindowTitleTruncate => {
                values
                    .window_title
                    .get_or_insert_with(Default::default)
                    .truncate_title_after_length = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "window_title.truncate_title_after_length"
                );
            }
            AshellField::KeyboardLayoutLabels => {
                let labels = parsed_value!(
                    error,
                    parse_keyboard_layout_labels,
                    value,
                    "keyboard_layout.labels"
                );
                match labels {
                    Some(labels) => {
                        values
                            .keyboard_layout
                            .get_or_insert_with(Default::default)
                            .labels = Some(labels);
                    }
                    None => {
                        if let Some(layout) = &mut values.keyboard_layout {
                            layout.labels = None;
                        }
                    }
                }
            }
            AshellField::SystemIndicators => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .indicators = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "system_info.indicators"
                );
            }
            AshellField::SystemInterval => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .interval =
                    parsed_value!(error, parse_optional_u64, value, "system_info.interval");
            }
            AshellField::SystemCpuWarn => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .cpu
                    .get_or_insert_with(Default::default)
                    .warn_threshold = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "system_info.cpu.warn_threshold"
                );
            }
            AshellField::SystemCpuAlert => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .cpu
                    .get_or_insert_with(Default::default)
                    .alert_threshold = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "system_info.cpu.alert_threshold"
                );
            }
            AshellField::SystemCpuFormat => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .cpu
                    .get_or_insert_with(Default::default)
                    .format = option;
            }
            AshellField::SystemMemoryWarn => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .memory
                    .get_or_insert_with(Default::default)
                    .warn_threshold = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "system_info.memory.warn_threshold"
                );
            }
            AshellField::SystemMemoryAlert => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .memory
                    .get_or_insert_with(Default::default)
                    .alert_threshold = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "system_info.memory.alert_threshold"
                );
            }
            AshellField::SystemMemoryFormat => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .memory
                    .get_or_insert_with(Default::default)
                    .format = option;
            }
            AshellField::SystemTemperatureWarn => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .temperature
                    .get_or_insert_with(Default::default)
                    .warn_threshold = parsed_value!(
                    error,
                    parse_optional_i32,
                    value,
                    "system_info.temperature.warn_threshold"
                );
            }
            AshellField::SystemTemperatureAlert => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .temperature
                    .get_or_insert_with(Default::default)
                    .alert_threshold = parsed_value!(
                    error,
                    parse_optional_i32,
                    value,
                    "system_info.temperature.alert_threshold"
                );
            }
            AshellField::SystemTemperatureSensor => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .temperature
                    .get_or_insert_with(Default::default)
                    .sensor = option;
            }
            AshellField::SystemTemperatureUnits => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .temperature
                    .get_or_insert_with(Default::default)
                    .units = option;
            }
            AshellField::SystemDiskWarn => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .disk
                    .get_or_insert_with(Default::default)
                    .warn_threshold = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "system_info.disk.warn_threshold"
                );
            }
            AshellField::SystemDiskAlert => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .disk
                    .get_or_insert_with(Default::default)
                    .alert_threshold = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "system_info.disk.alert_threshold"
                );
            }
            AshellField::SystemDiskFormat => {
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .disk
                    .get_or_insert_with(Default::default)
                    .format = option;
            }
            AshellField::SystemDiskMounts => {
                let mounts = value
                    .split(',')
                    .map(str::trim)
                    .filter(|mount| !mount.is_empty())
                    .map(str::to_owned)
                    .collect();
                values
                    .system_info
                    .get_or_insert_with(Default::default)
                    .disk
                    .get_or_insert_with(Default::default)
                    .mounts = Some(mounts);
            }
            AshellField::NotificationsFormat => {
                values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .format = option;
            }
            AshellField::NotificationsToastPosition => {
                values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .toast_position = option;
            }
            AshellField::NotificationsToastTimeout => {
                values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .toast_timeout = parsed_value!(
                    error,
                    parse_optional_u64,
                    value,
                    "notifications.toast_timeout"
                );
            }
            AshellField::NotificationsToastLimit => {
                values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .toast_limit = parsed_value!(
                    error,
                    parse_optional_u64,
                    value,
                    "notifications.toast_limit"
                );
            }
            AshellField::NotificationsToastMaxHeight => {
                values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .toast_max_height = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "notifications.toast_max_height"
                );
            }
            AshellField::NotificationsHistoryLimit => {
                values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .history_limit = parsed_value!(
                    error,
                    parse_optional_u64,
                    value,
                    "notifications.history_limit"
                );
            }
            AshellField::NotificationsBlocklist => {
                let blocklist = value
                    .split(',')
                    .map(str::trim)
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_owned)
                    .collect();
                values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .blocklist = Some(blocklist);
            }
            AshellField::TrayBlocklist => {
                let blocklist = value
                    .split(',')
                    .map(str::trim)
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_owned)
                    .collect();
                values.tray.get_or_insert_with(Default::default).blocklist = Some(blocklist);
            }
            AshellField::TrayRightClick => {
                values.tray.get_or_insert_with(Default::default).right_click = option;
            }
            AshellField::TempoClockFormat => {
                values
                    .tempo
                    .get_or_insert_with(Default::default)
                    .clock_format = option;
            }
            AshellField::TempoFormats => {
                let formats = value
                    .split(',')
                    .map(str::trim)
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_owned)
                    .collect();
                values.tempo.get_or_insert_with(Default::default).formats = Some(formats);
            }
            AshellField::TempoTimezones => {
                let timezones = value
                    .split(',')
                    .map(str::trim)
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_owned)
                    .collect();
                values.tempo.get_or_insert_with(Default::default).timezones = Some(timezones);
            }
            AshellField::TempoWeatherLocation => {
                values
                    .tempo
                    .get_or_insert_with(Default::default)
                    .weather_location = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "tempo.weather_location"
                );
            }
            AshellField::TempoWeatherIndicator => {
                values
                    .tempo
                    .get_or_insert_with(Default::default)
                    .weather_indicator = option;
            }
            AshellField::TempoWindSpeedUnit => {
                values
                    .tempo
                    .get_or_insert_with(Default::default)
                    .wind_speed_unit = option;
            }
            AshellField::MediaIndicatorFormat => {
                values
                    .media_player
                    .get_or_insert_with(Default::default)
                    .indicator_format = option;
            }
            AshellField::MediaIndicatorFields => {
                let fields = value
                    .split(',')
                    .map(str::trim)
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_owned)
                    .collect();
                values
                    .media_player
                    .get_or_insert_with(Default::default)
                    .indicator_fields = Some(fields);
            }
            AshellField::MediaMaxTextLength => {
                values
                    .media_player
                    .get_or_insert_with(Default::default)
                    .max_text_length = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "media_player.max_text_length"
                );
            }
            AshellField::MediaVisualizer => {
                values
                    .media_player
                    .get_or_insert_with(Default::default)
                    .indicator_visualizer = option;
            }
            AshellField::MediaFramerate => {
                values
                    .media_player
                    .get_or_insert_with(Default::default)
                    .visualizer_framerate = parsed_value!(
                    error,
                    parse_optional_u32,
                    value,
                    "media_player.visualizer_framerate"
                );
            }
            AshellField::MediaControlLeft => {
                values
                    .media_player
                    .get_or_insert_with(Default::default)
                    .indicator_controls
                    .get_or_insert_with(Default::default)
                    .left = option;
            }
            AshellField::MediaControlMiddle => {
                values
                    .media_player
                    .get_or_insert_with(Default::default)
                    .indicator_controls
                    .get_or_insert_with(Default::default)
                    .middle = option;
            }
            AshellField::MediaControlRight => {
                values
                    .media_player
                    .get_or_insert_with(Default::default)
                    .indicator_controls
                    .get_or_insert_with(Default::default)
                    .right = option;
            }
            AshellField::MediaControlScroll => {
                values
                    .media_player
                    .get_or_insert_with(Default::default)
                    .indicator_controls
                    .get_or_insert_with(Default::default)
                    .scroll = option;
            }
            AshellField::SettingsLockCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .lock_cmd = option;
            }
            AshellField::SettingsShutdownCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .shutdown_cmd = option;
            }
            AshellField::SettingsSuspendCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .suspend_cmd = option;
            }
            AshellField::SettingsHibernateCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .hibernate_cmd = option;
            }
            AshellField::SettingsRebootCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .reboot_cmd = option;
            }
            AshellField::SettingsLogoutCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .logout_cmd = option;
            }
            AshellField::SettingsBatteryFormat => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .battery_format = option;
            }
            AshellField::SettingsPeripheralBatteryFormat => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .peripheral_battery_format = option;
            }
            AshellField::SettingsAudioIndicatorFormat => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .audio_indicator_format = option;
            }
            AshellField::SettingsMicrophoneIndicatorFormat => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .microphone_indicator_format = option;
            }
            AshellField::SettingsNetworkIndicatorFormat => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .network_indicator_format = option;
            }
            AshellField::SettingsNetworkBackend => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .network_backend = option;
            }
            AshellField::SettingsBluetoothIndicatorFormat => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .bluetooth_indicator_format = option;
            }
            AshellField::SettingsBrightnessIndicatorFormat => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .brightness_indicator_format = option;
            }
            AshellField::SettingsAudioSinksMoreCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .audio_sinks_more_cmd = option;
            }
            AshellField::SettingsAudioSourcesMoreCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .audio_sources_more_cmd = option;
            }
            AshellField::SettingsAudioSinkPostSwitchCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .audio_sink_post_switch_cmd = option;
            }
            AshellField::SettingsAudioSourcePostSwitchCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .audio_source_post_switch_cmd = option;
            }
            AshellField::SettingsWifiMoreCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .wifi_more_cmd = option;
            }
            AshellField::SettingsVpnMoreCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .vpn_more_cmd = option;
            }
            AshellField::SettingsBluetoothMoreCmd => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .bluetooth_more_cmd = option;
            }
            AshellField::SettingsVolumeStep => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .volume_step =
                    parsed_value!(error, parse_optional_u8, value, "settings.volume_step");
            }
            AshellField::SettingsMaxVolume => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .max_volume =
                    parsed_value!(error, parse_optional_u8, value, "settings.max_volume");
            }
            AshellField::SettingsPeripheralIndicators => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .peripheral_indicators = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "settings.peripheral_indicators"
                );
            }
            AshellField::SettingsIndicators => {
                values
                    .settings
                    .get_or_insert_with(Default::default)
                    .indicators = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "settings.indicators"
                );
            }
            AshellField::AppearanceFontName => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .font_name = option;
            }
            AshellField::AppearanceFontWeight => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .font_weight = option;
            }
            AshellField::AppearanceScaleFactor => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .scale_factor =
                    parsed_value!(error, parse_optional_f64, value, "appearance.scale_factor");
            }
            AshellField::AppearanceOpacity => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .opacity = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.opacity"
                );
            }
            AshellField::AppearanceBackgroundColor => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .background_color = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.background_color"
                );
            }
            AshellField::AppearancePrimaryColor => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .primary_color = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.primary_color"
                );
            }
            AshellField::AppearanceSuccessColor => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .success_color = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.success_color"
                );
            }
            AshellField::AppearanceWarningColor => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .warning_color = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.warning_color"
                );
            }
            AshellField::AppearanceDangerColor => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .danger_color = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.danger_color"
                );
            }
            AshellField::AppearanceTextColor => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .text_color = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.text_color"
                );
            }
            AshellField::AppearanceWorkspaceColors => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .workspace_colors = parsed_value!(
                    error,
                    parse_optional_toml_array,
                    value,
                    "appearance.workspace_colors"
                );
            }
            AshellField::AppearanceSpecialWorkspaceColors => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .special_workspace_colors = parsed_value!(
                    error,
                    parse_optional_toml_array,
                    value,
                    "appearance.special_workspace_colors"
                );
            }
            AshellField::AppearanceBlur => {
                values.appearance.get_or_insert_with(Default::default).blur = option;
            }
            AshellField::AppearanceModules => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .modules = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.modules"
                );
            }
            AshellField::AppearanceBarSurface => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .bar
                    .get_or_insert_with(Default::default)
                    .surface = option;
            }
            AshellField::AppearanceBarRadius => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .bar
                    .get_or_insert_with(Default::default)
                    .radius = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.bar.radius"
                );
            }
            AshellField::AppearanceBarMargin => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .bar
                    .get_or_insert_with(Default::default)
                    .margin = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.bar.margin"
                );
            }
            AshellField::AppearanceBarPadding => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .bar
                    .get_or_insert_with(Default::default)
                    .padding = parsed_value!(
                    error,
                    parse_optional_toml_value,
                    value,
                    "appearance.bar.padding"
                );
            }
            AshellField::AppearanceBarBorderWidth => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .bar
                    .get_or_insert_with(Default::default)
                    .border
                    .get_or_insert_with(Default::default)
                    .width = parsed_value!(
                    error,
                    parse_optional_f64,
                    value,
                    "appearance.bar.border.width"
                );
            }
            AshellField::AppearanceBarBorderColor => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .bar
                    .get_or_insert_with(Default::default)
                    .border
                    .get_or_insert_with(Default::default)
                    .color = option;
            }
            AshellField::AppearanceMenuBackdrop => {
                values
                    .appearance
                    .get_or_insert_with(Default::default)
                    .menu
                    .get_or_insert_with(Default::default)
                    .backdrop =
                    parsed_value!(error, parse_optional_f64, value, "appearance.menu.backdrop");
            }
            AshellField::ModulesLeft => {
                values.modules.get_or_insert_with(Default::default).left =
                    parsed_value!(error, parse_optional_toml_value, value, "modules.left");
            }
            AshellField::ModulesCenter => {
                values.modules.get_or_insert_with(Default::default).center =
                    parsed_value!(error, parse_optional_toml_value, value, "modules.center");
            }
            AshellField::ModulesRight => {
                values.modules.get_or_insert_with(Default::default).right =
                    parsed_value!(error, parse_optional_toml_value, value, "modules.right");
            }
            AshellField::Outputs
            | AshellField::EscKey
            | AshellField::AnimationsEnabled
            | AshellField::OsdEnabled
            | AshellField::OsdVolumePercentage
            | AshellField::OsdBrightnessPercentage
            | AshellField::WorkspacesGroupByMonitor
            | AshellField::WorkspacesFilling
            | AshellField::WorkspacesSpecial
            | AshellField::WorkspacesVirtual
            | AshellField::NotificationsShowTimestamps
            | AshellField::NotificationsShowBodies
            | AshellField::NotificationsGrouped
            | AshellField::NotificationsToast
            | AshellField::NotificationsToastTimeoutBar
            | AshellField::MediaMenuVisualizer
            | AshellField::SettingsBatteryHideWhenFull
            | AshellField::SettingsPeripheralExpanded
            | AshellField::SettingsBatteryHealth
            | AshellField::SettingsRemoveAirplane
            | AshellField::SettingsRemoveIdle
            | AshellField::SettingsRemoveDnd
            | AshellField::SettingsEnableTooltips
            | AshellField::SettingsKeyboardBacklight => {}
        }
        self.render_ashell_draft();
    }

    fn update_ashell_bool(&mut self, field: AshellField, value: bool) {
        let Some(form) = &mut self.ashell_form else {
            return;
        };
        match field {
            AshellField::EscKey => form.values.enable_esc_key = Some(value),
            AshellField::AnimationsEnabled => {
                form.values
                    .animations
                    .get_or_insert_with(Default::default)
                    .enabled = Some(value);
            }
            AshellField::OsdEnabled => {
                form.values.osd.get_or_insert_with(Default::default).enabled = Some(value);
            }
            AshellField::OsdVolumePercentage => {
                form.values
                    .osd
                    .get_or_insert_with(Default::default)
                    .show_volume_percentage = Some(value);
            }
            AshellField::OsdBrightnessPercentage => {
                form.values
                    .osd
                    .get_or_insert_with(Default::default)
                    .show_brightness_percentage = Some(value);
            }
            AshellField::WorkspacesGroupByMonitor => {
                form.values
                    .workspaces
                    .get_or_insert_with(Default::default)
                    .group_by_monitor = Some(value);
            }
            AshellField::WorkspacesFilling => {
                form.values
                    .workspaces
                    .get_or_insert_with(Default::default)
                    .enable_workspace_filling = Some(value);
            }
            AshellField::WorkspacesSpecial => {
                form.values
                    .workspaces
                    .get_or_insert_with(Default::default)
                    .disable_special_workspaces = Some(value);
            }
            AshellField::WorkspacesVirtual => {
                form.values
                    .workspaces
                    .get_or_insert_with(Default::default)
                    .enable_virtual_desktops = Some(value);
            }
            AshellField::NotificationsShowTimestamps => {
                form.values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .show_timestamps = Some(value);
            }
            AshellField::NotificationsShowBodies => {
                form.values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .show_bodies = Some(value);
            }
            AshellField::NotificationsGrouped => {
                form.values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .grouped = Some(value);
            }
            AshellField::NotificationsToast => {
                form.values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .toast = Some(value);
            }
            AshellField::NotificationsToastTimeoutBar => {
                form.values
                    .notifications
                    .get_or_insert_with(Default::default)
                    .toast_timeout_bar = Some(value);
            }
            AshellField::MediaMenuVisualizer => {
                form.values
                    .media_player
                    .get_or_insert_with(Default::default)
                    .menu_visualizer = Some(value);
            }
            AshellField::SettingsBatteryHideWhenFull => {
                form.values
                    .settings
                    .get_or_insert_with(Default::default)
                    .battery_hide_when_full = Some(value);
            }
            AshellField::SettingsPeripheralExpanded => {
                form.values
                    .settings
                    .get_or_insert_with(Default::default)
                    .peripheral_expanded_by_default = Some(value);
            }
            AshellField::SettingsBatteryHealth => {
                form.values
                    .settings
                    .get_or_insert_with(Default::default)
                    .battery_health = Some(value);
            }
            AshellField::SettingsRemoveAirplane => {
                form.values
                    .settings
                    .get_or_insert_with(Default::default)
                    .remove_airplane_btn = Some(value);
            }
            AshellField::SettingsRemoveIdle => {
                form.values
                    .settings
                    .get_or_insert_with(Default::default)
                    .remove_idle_btn = Some(value);
            }
            AshellField::SettingsRemoveDnd => {
                form.values
                    .settings
                    .get_or_insert_with(Default::default)
                    .remove_dnd_btn = Some(value);
            }
            AshellField::SettingsEnableTooltips => {
                form.values
                    .settings
                    .get_or_insert_with(Default::default)
                    .enable_tooltips = Some(value);
            }
            AshellField::SettingsKeyboardBacklight => {
                form.values
                    .settings
                    .get_or_insert_with(Default::default)
                    .keyboard_backlight_slider = Some(value);
            }
            _ => {}
        }
        self.render_ashell_draft();
    }

    fn update_ashell_outputs(&mut self, value: &str) {
        if let Some(form) = &mut self.ashell_form {
            let key = ashell_raw_key(AshellField::Outputs);
            form.raw
                .insert(key.clone(), (AshellField::Outputs, value.to_owned()));
            form.raw_dirty.insert(key);
            self.mark_draft_render_pending(Component::Ashell);
        }
    }

    fn apply_ashell_outputs_now(&mut self, value: &str) {
        let parsed = {
            let Some(form) = &mut self.ashell_form else {
                return;
            };
            match parse_optional_toml_value(value, "outputs") {
                Ok(parsed) => parsed,
                Err(message) => {
                    form.error = Some(message);
                    return;
                }
            }
        };
        if let Some(form) = &mut self.ashell_form {
            form.values.outputs = parsed;
        }
        self.render_ashell_draft();
    }

    fn render_ashell_draft(&mut self) {
        if self.in_raw_commit {
            return;
        }
        let Some(form) = &mut self.ashell_form else {
            return;
        };
        if !form.raw_error {
            form.error = None;
        }
        self.mark_draft_render_pending(Component::Ashell);
    }

    fn commit_ashell_raw(&mut self) {
        let entries: Vec<(String, AshellField, String)> = {
            let Some(form) = self.ashell_form.as_mut() else {
                return;
            };
            form.error = None;
            form.raw_error = false;
            let dirty = std::mem::take(&mut form.raw_dirty);
            dirty
                .into_iter()
                .filter_map(|key| {
                    form.raw
                        .get(&key)
                        .map(|(field, value)| (key, *field, value.clone()))
                })
                .collect()
        };
        self.in_raw_commit = true;
        let mut first_error = None;
        let mut failed = BTreeSet::new();
        for (key, field, value) in entries {
            if let Some(form) = &mut self.ashell_form {
                form.error = None;
            }
            if field == AshellField::Outputs {
                self.apply_ashell_outputs_now(&value);
            } else {
                self.apply_ashell_text_now(field, &value);
            }
            record_raw_failure(
                self.ashell_form
                    .as_ref()
                    .and_then(|form| form.error.clone()),
                &mut first_error,
                &mut failed,
                key,
            );
        }
        self.in_raw_commit = false;
        if let Some(form) = &mut self.ashell_form {
            form.raw_dirty.extend(failed);
            form.error = first_error;
            form.raw_error = form.error.is_some();
        }
    }

    fn flush_ashell_draft(&mut self, clear_error: bool) {
        self.commit_ashell_raw();
        self.draft_render_pending.remove(&Component::Ashell);
        self.validation_cache.remove(&Component::Ashell);
        *self
            .draft_render_count
            .entry(Component::Ashell)
            .or_default() += 1;
        let result = {
            let Some(form) = &mut self.ashell_form else {
                return;
            };
            let AshellForm {
                baseline,
                values,
                render_cache,
                ..
            } = form;
            ashell::apply::apply_cached(baseline, render_cache, values)
        };
        match result {
            Ok(draft) => {
                if let Some(form) = &mut self.ashell_form
                    && clear_error
                    && !form.raw_error
                {
                    form.error = None;
                }
                if let Some(editor) = self.editors.get_mut(&Component::Ashell) {
                    editor.draft = draft.into_bytes();
                    editor.dirty = editor.draft != editor.original;
                    editor.notice = None;
                }
            }
            Err(error) => {
                if let Some(form) = &mut self.ashell_form {
                    form.error = Some(error.to_string());
                    form.raw_error = !form.raw.is_empty();
                }
            }
        }
    }

    fn any_dirty(&self) -> bool {
        self.editors.values().any(|editor| editor.dirty)
            || !self.draft_render_pending.is_empty()
            || self.settings.dirty()
            || self.theming.window_buttons != self.theming.window_buttons_baseline
    }

    fn set_language(&mut self, tag: &str) {
        let Some(locale) = Locale::from_tag(tag) else {
            return;
        };
        let Ok(next) = Translator::new(locale) else {
            return;
        };
        self.locale = locale;
        self.translator = next;
        self.preferences.language = Some(locale.tag().to_owned());
        if let Ok(paths) = &self.paths {
            let _ = self.preferences.save(&paths.preferences);
        }
    }

    fn set_awww_resize(&mut self, mode: ResizeMode) {
        if self.preferences.resize() == mode {
            return;
        }
        self.preferences.awww_resize = Some(mode);
        self.awww_resize_error = None;
        let failed = self.paths.as_ref().ok().and_then(|paths| {
            self.preferences
                .save(&paths.preferences)
                .err()
                .map(|error| error.to_string())
        });
        self.awww_resize_error = failed;
    }

    fn awww_resize(&self) -> ResizeMode {
        self.preferences.resize()
    }

    fn window_title(&self, id: window::Id) -> String {
        match self.windows.get(&id) {
            Some(WindowKind::Main) => self.tr("app-title", &[]),
            Some(WindowKind::About) => self.tr("about-title", &[]),
            Some(WindowKind::Preferences) => self.tr("preferences-title", &[]),
            Some(WindowKind::ModuleLayout) => self.tr("module-layout", &[]),
            Some(WindowKind::CustomModules) => self.tr("custom-modules", &[]),
            Some(WindowKind::AshellButtons) => self.tr("settings-buttons", &[]),
            Some(WindowKind::NiriOutputs) => self.tr("niri-outputs", &[]),
            Some(WindowKind::NiriLists) => self.tr("niri-lists", &[]),
            Some(WindowKind::NiriBinds) => self.tr("niri-binds", &[]),
            Some(WindowKind::Validation) => self.tr("validation-title", &[]),
            Some(WindowKind::AwwwPicker) => self.tr("awww-browse-title", &[]),
            Some(WindowKind::Confirm(_)) => self.tr("confirm-title", &[]),
            None => self.tr("app-title", &[]),
        }
    }

    fn view(&self, window_id: window::Id) -> Element<'_, Message> {
        let raw_body: Element<'_, Message> = match self.windows.get(&window_id) {
            Some(WindowKind::Main) => self.view_main(),
            Some(WindowKind::About) => self.view_about(window_id),
            Some(WindowKind::Preferences) => self.view_preferences(window_id),
            Some(WindowKind::ModuleLayout) => self.view_module_layout(window_id),
            Some(WindowKind::CustomModules) => self.view_custom_modules(window_id),
            Some(WindowKind::AshellButtons) => self.view_buttons(window_id),
            Some(WindowKind::NiriOutputs) => self.view_niri_outputs(window_id),
            Some(WindowKind::NiriLists) => self.view_niri_lists(window_id),
            Some(WindowKind::NiriBinds) => self.view_niri_binds(window_id),
            Some(WindowKind::Validation) => self.view_validation(window_id),
            Some(WindowKind::AwwwPicker) => self.view_awww_picker(window_id),
            Some(WindowKind::Confirm(kind)) => self.view_confirm(window_id, *kind),
            None => container(text("")).into(),
        };
        let body: Element<'_, Message> =
            if matches!(self.windows.get(&window_id), Some(WindowKind::Main)) {
                raw_body
            } else {
                container(raw_body)
                    .padding(12)
                    .width(Fill)
                    .height(Fill)
                    .style(theme::content_card)
                    .into()
            };
        let maximized = self
            .window_maximized
            .get(&window_id)
            .copied()
            .unwrap_or(false);
        let header = HeaderBar::new(
            self.window_title(window_id),
            window_id,
            self.system_appearance.buttons.clone(),
        )
        .maximized(maximized)
        .minimize_tooltip(self.tr("window-minimize-tooltip", &[]))
        .maximize_tooltip(self.tr("window-maximize-tooltip", &[]))
        .restore_tooltip(self.tr("window-restore-tooltip", &[]))
        .close_tooltip(self.tr("window-close-tooltip", &[]))
        .on_drag(Message::HeaderDrag(window_id))
        .on_minimize(Message::HeaderMinimize(window_id))
        .on_maximize(Message::HeaderMaximize(window_id))
        .on_close(Message::HeaderClose(window_id))
        .view();
        container(column![header, container(body).width(Fill).height(Fill)])
            .width(Fill)
            .height(Fill)
            .style(theme::window_background_style)
            .into()
    }

    fn layout_mode(&self) -> LayoutMode {
        layout_mode_for_width(self.main_window_width)
    }

    fn responsive_field<'a>(
        &self,
        label: String,
        control: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let label = text(label).size(14);
        if self.layout_mode() == LayoutMode::Narrow {
            column![label, control.into()].spacing(4).width(Fill).into()
        } else {
            row![label, control.into()]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
        }
    }

    fn view_main(&self) -> Element<'_, Message> {
        let mode = self.layout_mode();
        let navigation = if mode == LayoutMode::Wide {
            self.view_sidebar()
        } else {
            self.view_rail()
        };
        let content = self.view_content(mode);
        let status = container(text(self.status_text()).size(12))
            .padding([7, 16])
            .width(Fill)
            .style(theme::status_bar);

        container(column![row![navigation, content].height(Fill), status])
            .width(Fill)
            .height(Fill)
            .into()
    }

    fn nav_item(
        &self,
        icon: &'static [u8],
        label: String,
        selected: bool,
        message: Message,
    ) -> Element<'_, Message> {
        button(
            row![themed_icon(icon, selected, 16.0), text(label).size(14)]
                .spacing(10)
                .align_y(Alignment::Center),
        )
        .style(move |palette_theme, status| theme::nav_button(palette_theme, status, selected))
        .width(Fill)
        .padding([8, 12])
        .on_press(message)
        .into()
    }

    fn rail_nav_item(
        &self,
        label: String,
        icon: &'static [u8],
        selected: bool,
        message: Message,
    ) -> Element<'_, Message> {
        let button = button(
            container(themed_icon(icon, selected, 18.0))
                .width(Fill)
                .height(Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .style(move |palette_theme, status| theme::nav_button(palette_theme, status, selected))
        .width(Length::Fixed(44.0))
        .height(Length::Fixed(40.0))
        .padding(0)
        .on_press(message);
        tooltip::Tooltip::new(button, text(label).size(12), tooltip::Position::Right)
            .gap(4)
            .padding(4)
            .delay(Duration::from_millis(300))
            .style(container::rounded_box)
            .into()
    }

    fn nav_entries(&self) -> Vec<NavEntry> {
        let mut entries = vec![NavEntry {
            label: self.tr("nav-overview", &[]),
            icon: ICON_OVERVIEW,
            selected: self.section == Section::Overview,
            message: Message::ShowOverview,
            group: NavGroup::Main,
        }];
        for component in Component::ALL {
            if self.component_available(component) {
                let icon = match component {
                    Component::Ashell => ICON_ASHELL,
                    Component::Niri => ICON_NIRI,
                    Component::Greetd => ICON_GREETD,
                    Component::Regreet => ICON_REGREET,
                    Component::Veila => ICON_VEILA,
                    Component::Stasis => ICON_STASIS,
                    Component::Raffi => ICON_RAFFI,
                    Component::LogNotify => ICON_LOG_NOTIFY,
                    Component::Awww => ICON_AWWW,
                    Component::AwwwSession => ICON_AWWW_SESSION,
                };
                entries.push(NavEntry {
                    label: self.component_name(component),
                    icon,
                    selected: self.section.component() == Some(component),
                    message: Message::SelectComponent(component),
                    group: NavGroup::Main,
                });
            }
        }
        if self.theming_available() {
            entries.push(NavEntry {
                label: self.tr("nav-theming", &[]),
                icon: ICON_THEMING,
                selected: self.section == Section::Theming,
                message: Message::OpenTheming,
                group: NavGroup::Main,
            });
        }
        if self.apps_available() {
            entries.push(NavEntry {
                label: self.tr("section-apps-title", &[]),
                icon: ICON_APPS,
                selected: self.section == Section::Apps,
                message: Message::OpenApps,
                group: NavGroup::Main,
            });
        }
        entries.push(NavEntry {
            label: self.tr("nav-settings", &[]),
            icon: ICON_SETTINGS,
            selected: self.section == Section::Settings,
            message: Message::OpenSettings,
            group: NavGroup::Main,
        });
        entries.push(NavEntry {
            label: self.tr("nav-refresh", &[]),
            icon: ICON_REFRESH,
            selected: false,
            message: Message::RefreshDetection,
            group: NavGroup::Main,
        });
        entries.push(NavEntry {
            label: self.tr("nav-about", &[]),
            icon: ICON_ABOUT,
            selected: false,
            message: Message::OpenAbout,
            group: NavGroup::Footer,
        });
        entries.push(NavEntry {
            label: self.tr("nav-preferences", &[]),
            icon: ICON_PREFERENCES,
            selected: false,
            message: Message::OpenPreferences,
            group: NavGroup::Footer,
        });
        entries.push(NavEntry {
            label: self.tr("nav-quit", &[]),
            icon: ICON_QUIT,
            selected: false,
            message: Message::Quit,
            group: NavGroup::Footer,
        });
        entries
    }

    fn sidebar_footer_item(
        &self,
        icon: &'static [u8],
        label: String,
        message: Message,
    ) -> Element<'_, Message> {
        button(
            row![themed_icon(icon, false, 16.0), text(label).size(14)]
                .spacing(10)
                .align_y(Alignment::Center),
        )
        .style(theme::sidebar_button)
        .width(Fill)
        .padding([8, 12])
        .on_press(message)
        .into()
    }

    fn rail_footer_item(
        &self,
        label: String,
        icon: &'static [u8],
        message: Message,
    ) -> Element<'_, Message> {
        let button = button(
            container(themed_icon(icon, false, 18.0))
                .width(Fill)
                .height(Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .style(theme::sidebar_button)
        .width(Length::Fixed(44.0))
        .height(Length::Fixed(40.0))
        .padding(0)
        .on_press(message);
        tooltip::Tooltip::new(button, text(label).size(12), tooltip::Position::Right)
            .gap(4)
            .padding(4)
            .delay(Duration::from_millis(300))
            .style(container::rounded_box)
            .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let header = column![
            text(self.tr("app-title", &[]))
                .size(20)
                .font(theme::HEADING_FONT),
            text(self.tr("phase-label", &[]))
                .size(12)
                .style(theme::muted_text_style),
        ]
        .spacing(2);

        let mut nav: Vec<Element<'_, Message>> = Vec::new();
        let mut footer_items: Vec<Element<'_, Message>> = Vec::new();
        for entry in self.nav_entries() {
            match entry.group {
                NavGroup::Main => {
                    nav.push(self.nav_item(entry.icon, entry.label, entry.selected, entry.message))
                }
                NavGroup::Footer => footer_items.push(self.sidebar_footer_item(
                    entry.icon,
                    entry.label,
                    entry.message,
                )),
            }
        }
        let has_footer = !footer_items.is_empty();
        let footer = column![
            text(format!(
                "{} v{}",
                self.tr("app-title", &[]),
                env!("CARGO_PKG_VERSION")
            ))
            .size(12)
            .style(theme::muted_text_style),
            column(footer_items).spacing(4),
        ]
        .spacing(6);
        let mut items = column![
            header,
            container(space())
                .height(1)
                .width(Fill)
                .style(theme::divider),
            scrollable(column(nav).spacing(4).width(Fill))
                .height(Fill)
                .width(Fill),
        ]
        .spacing(10);
        if has_footer {
            items = items.push(
                container(space())
                    .height(1)
                    .width(Fill)
                    .style(theme::divider),
            );
            items = items.push(footer);
        }
        container(items)
            .width(Length::Fixed(SIDEBAR_WIDTH))
            .height(Fill)
            .padding([14, 10])
            .style(theme::sidebar_panel)
            .into()
    }

    fn view_rail(&self) -> Element<'_, Message> {
        let brand = tooltip::Tooltip::new(
            container(
                svg(svg::Handle::from_memory(ICON_BRAND))
                    .width(22)
                    .height(22)
                    .style(|palette_theme: &Theme, _| svg::Style {
                        color: Some(palette_theme.palette().primary),
                    }),
            )
            .width(Fill)
            .align_x(Alignment::Center),
            text(self.tr("app-title", &[])).size(12),
            tooltip::Position::Right,
        )
        .gap(4)
        .padding(4)
        .delay(Duration::from_millis(300))
        .style(container::rounded_box);

        let mut nav: Vec<Element<'_, Message>> = Vec::new();
        let mut footer_items: Vec<Element<'_, Message>> = Vec::new();
        for entry in self.nav_entries() {
            match entry.group {
                NavGroup::Main => nav.push(self.rail_nav_item(
                    entry.label,
                    entry.icon,
                    entry.selected,
                    entry.message,
                )),
                NavGroup::Footer => {
                    footer_items.push(self.rail_footer_item(entry.label, entry.icon, entry.message))
                }
            }
        }
        let footer_column = column(footer_items).spacing(6);
        let items = column![
            brand,
            container(space())
                .height(1)
                .width(Fill)
                .style(theme::divider),
            scrollable(column(nav).spacing(6).width(Fill))
                .height(Fill)
                .width(Fill),
            container(space())
                .height(1)
                .width(Fill)
                .style(theme::divider),
            footer_column,
        ]
        .spacing(8);
        container(items)
            .width(Length::Fixed(NAV_RAIL_WIDTH))
            .height(Fill)
            .padding([10, 8])
            .style(theme::sidebar_panel)
            .into()
    }

    fn view_content(&self, mode: LayoutMode) -> Element<'_, Message> {
        let body: Element<'_, Message> = match self.section {
            Section::Overview => self.view_overview(),
            Section::Ashell => self.view_ashell(),
            Section::Niri => self.view_niri(),
            Section::Greetd => self.view_greetd(),
            Section::Regreet => self.view_regreet(),
            Section::Veila => self.view_veila(),
            Section::Stasis => self.view_stasis(),
            Section::Raffi => self.view_raffi(),
            Section::LogNotify => self.view_log_notify(),
            Section::Awww => self.view_awww(),
            Section::AwwwSession => self.view_awww_session(),
            Section::Apps => self.view_apps(),
            Section::Theming => self.view_theming(),
            Section::Settings => self.view_settings(),
        };
        let padding = match mode {
            LayoutMode::Wide => 24.0,
            LayoutMode::Compact => 16.0,
            LayoutMode::Narrow => 12.0,
        };
        let page = container(body)
            .padding(padding)
            .width(Fill)
            .max_width(CONTENT_MAX_WIDTH)
            .style(theme::content_card);
        let centered = container(page).width(Fill).align_x(Alignment::Center);

        scrollable(container(centered).padding(padding).width(Fill))
            .height(Fill)
            .width(Fill)
            .into()
    }

    fn view_overview(&self) -> Element<'_, Message> {
        let mut items = column![
            text(self.tr("overview-title", &[]))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("overview-subtitle", &[]))
                .size(14)
                .style(theme::muted_text_style),
            text(""),
            text(self.tr("overview-detected", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);

        let mut found = false;
        for (name, path) in [
            ("ashell-validate", self.detection.ashell_validate.as_deref()),
            ("greetd-validate", self.detection.greetd_validate.as_deref()),
            ("veila-validate", self.detection.veila_validate.as_deref()),
            ("stasis-validate", self.detection.stasis_validate.as_deref()),
            ("raffi-validate", self.detection.raffi_validate.as_deref()),
        ] {
            items = items.push(text(self.tr(
                "overview-component",
                &[
                    ("name", name),
                    (
                        "path",
                        &path.map_or_else(
                            || "not found".to_owned(),
                            |path| path.display().to_string(),
                        ),
                    ),
                ],
            )));
        }
        for component in Component::ALL {
            let name = self.component_name(component);
            match self.detection.binary(component) {
                Some(path) => {
                    found = true;
                    items = items.push(text(self.tr(
                        "overview-component",
                        &[
                            ("name", name.as_str()),
                            ("path", &path.display().to_string()),
                        ],
                    )));
                }
                None => {
                    items = items.push(text(
                        self.tr("overview-missing", &[("name", name.as_str())]),
                    ));
                }
            }
        }

        if !found {
            items = items.push(text(self.tr("overview-none", &[])));
        }

        items = items.push(text(""));
        items = items.push(text(self.tr("overview-hidden-hint", &[])));

        items.into()
    }

    fn view_theming(&self) -> Element<'_, Message> {
        let status = self.theming.status.as_ref();
        let available = status.is_some_and(|status| status.available);
        let pending = self.theming.pending_apply.is_some();
        let refresh_pending = self.theming.refresh_pending;
        let config_path = self
            .paths
            .as_ref()
            .ok()
            .map(|paths| paths.ashell.display().to_string());
        let mut items = column![
            text(self.tr("theming-title", &[]))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("theming-subtitle", &[]))
                .size(14)
                .style(theme::muted_text_style),
            row![
                button(text(self.tr("theming-reload", &[])))
                    .style(theme::sidebar_button)
                    .on_press_maybe((!pending).then_some(Message::ReloadTheming)),
                button(text(self.tr("theming-apply", &[])))
                    .style(theme::primary_button)
                    .on_press_maybe(
                        (available && !pending && !refresh_pending)
                            .then_some(Message::ApplyTheming),
                    ),
            ]
            .spacing(8),
        ]
        .spacing(10);

        if let Some(path) = config_path.as_deref() {
            items = items.push(text(self.tr("theming-config", &[("path", path)])));
        }
        if pending {
            items = items.push(text(self.tr("theming-apply-pending", &[])));
        }
        if let Some(error) = &self.theming.error {
            items = items.push(
                container(text(error.clone()))
                    .padding([8, 12])
                    .width(Fill)
                    .style(theme::error_banner),
            );
        }
        if let Some(notice) = &self.theming.notice {
            items = items.push(
                container(text(notice.clone()))
                    .padding([8, 12])
                    .width(Fill)
                    .style(theme::notice_banner),
            );
        }
        if !available {
            items = items.push(
                text(self.tr("theming-inactive", &[]))
                    .size(18)
                    .font(theme::HEADING_FONT),
            );
            if let Some(path) = config_path.as_deref() {
                items = items.push(text(self.tr("theming-inactive-detail", &[("path", path)])));
            }
        }

        if let Some(snapshot) = &self.theming.snapshot {
            items = items.push(
                text(self.tr("theming-palette", &[]))
                    .size(18)
                    .font(theme::HEADING_FONT),
            );
            items = items.push(text(
                self.tr("theming-source", &[("source", snapshot.source.as_str())]),
            ));
            let mode = self.tr(
                if snapshot.dark {
                    "theming-mode-dark"
                } else {
                    "theming-mode-light"
                },
                &[],
            );
            items = items.push(text(self.tr("theming-mode", &[("mode", mode.as_str())])));
            let colors = &snapshot.colors;
            for (label_key, hex) in [
                ("theming-color-background", colors.background.as_str()),
                ("theming-color-foreground", colors.foreground.as_str()),
                ("theming-color-primary", colors.primary.as_str()),
                ("theming-color-secondary", colors.secondary.as_str()),
                ("theming-color-surface", colors.surface.as_str()),
                ("theming-color-error", colors.error.as_str()),
                ("theming-color-success", colors.success.as_str()),
                ("theming-color-warning", colors.warning.as_str()),
                ("theming-color-outline", colors.outline.as_str()),
                ("theming-color-muted", colors.muted.as_str()),
            ] {
                let color = theme::parse_color(hex).unwrap_or(iced::Color::TRANSPARENT);
                let swatch =
                    container(text(""))
                        .width(22)
                        .height(22)
                        .style(move |_| container::Style {
                            background: Some(iced::Background::Color(color)),
                            border: iced::Border {
                                color: iced::Color::from_rgb8(0x80, 0x80, 0x80),
                                width: 1.0,
                                radius: 3.0.into(),
                            },
                            ..container::Style::default()
                        });
                items = items.push(
                    row![swatch, text(self.tr(label_key, &[])), text(hex.to_owned())].spacing(8),
                );
            }
            items = items.push(
                text(self.tr("theming-fonts", &[]))
                    .size(18)
                    .font(theme::HEADING_FONT),
            );
            let fonts = &snapshot.fonts;
            for (label_key, value) in [
                ("theming-font-ui", fonts.ui.clone()),
                ("theming-font-mono", fonts.mono.clone()),
                ("theming-font-weight", fonts.weight.to_string()),
                ("theming-font-scale", fonts.scale.to_string()),
            ] {
                let display = if value.is_empty() {
                    self.tr("theming-font-unset", &[])
                } else {
                    value
                };
                items = items.push(text(self.tr(label_key, &[("value", display.as_str())])));
            }
            if let Some(radius) = snapshot.corner_radius {
                let value = radius.to_string();
                items = items.push(text(
                    self.tr("theming-radius", &[("value", value.as_str())]),
                ));
            }
            if !snapshot.workspace_colors.is_empty() {
                let value = snapshot.workspace_colors.join(", ");
                items = items.push(text(
                    self.tr("theming-workspace-colors", &[("value", value.as_str())]),
                ));
            }
            if !snapshot.special_workspace_colors.is_empty() {
                let value = snapshot.special_workspace_colors.join(", ");
                items = items.push(text(self.tr(
                    "theming-special-workspace-colors",
                    &[("value", value.as_str())],
                )));
            }
        }

        let minimize_toggle = checkbox(self.theming.window_buttons.minimize)
            .label(self.tr("theming-show-minimize", &[]));
        let maximize_toggle = checkbox(self.theming.window_buttons.maximize)
            .label(self.tr("theming-show-maximize", &[]));
        let close_toggle =
            checkbox(self.theming.window_buttons.close).label(self.tr("theming-show-close", &[]));
        let toggles = if pending {
            column![minimize_toggle, maximize_toggle, close_toggle].spacing(6)
        } else {
            column![
                minimize_toggle
                    .on_toggle(|value| Message::ThemingWindowButton(WindowButton::Minimize, value)),
                maximize_toggle
                    .on_toggle(|value| Message::ThemingWindowButton(WindowButton::Maximize, value)),
                close_toggle
                    .on_toggle(|value| Message::ThemingWindowButton(WindowButton::Close, value)),
            ]
            .spacing(6)
        };
        items = items.push(toggles);
        items = items.push(text(self.tr("theming-window-buttons-hint", &[])));

        if let Some(status) = status
            && !status.targets.is_empty()
        {
            items = items.push(
                text(self.tr("theming-targets", &[]))
                    .size(18)
                    .font(theme::HEADING_FONT),
            );
            for target in &status.targets {
                let availability = self.tr(
                    if target.available {
                        "theming-target-available"
                    } else {
                        "theming-target-unavailable"
                    },
                    &[],
                );
                let mut line = format!(
                    "{}: {availability}",
                    self.tr(theming_target_key(target.target), &[])
                );
                if let Some(detail) = &target.detail {
                    line.push_str(&format!(" ({detail})"));
                }
                items = items.push(text(line));
            }
        }

        if let Some(report) = &self.theming.report {
            items = items.push(
                text(self.tr("theming-report", &[]))
                    .size(18)
                    .font(theme::HEADING_FONT),
            );
            for result in &report.results {
                let outcome = self.tr(
                    match result.outcome {
                        ThemingOutcome::Written => "theming-report-written",
                        ThemingOutcome::Skipped => "theming-report-skipped",
                        ThemingOutcome::Failed => "theming-report-failed",
                    },
                    &[],
                );
                let mut line = format!(
                    "{}: {outcome}",
                    self.tr(theming_target_key(result.target), &[])
                );
                if let Some(detail) = &result.detail {
                    line.push_str(&format!(" ({detail})"));
                }
                items = items.push(text(line));
            }
        }

        items.into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        let pending = self.settings.pending.is_some();
        let path = self.settings.path.display().to_string();
        let can_save = !pending && self.settings.load_error.is_none() && self.settings.dirty();
        let mut items = column![
            text(self.tr("settings-title", &[]))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("settings-subtitle", &[]))
                .size(14)
                .style(theme::muted_text_style),
            text(self.tr("settings-path", &[("path", path.as_str())])),
            row![
                button(text(self.tr("settings-reload", &[])))
                    .style(theme::sidebar_button)
                    .on_press_maybe((!pending).then_some(Message::SettingsReload)),
                button(text(self.tr("settings-save", &[])))
                    .style(theme::primary_button)
                    .on_press_maybe(can_save.then_some(Message::SettingsApply)),
            ]
            .spacing(8),
        ]
        .spacing(10);
        if let Some(error) = &self.settings.load_error {
            items = items.push(text(
                self.tr("settings-config-error", &[("error", error.as_str())]),
            ));
        }
        if let Some(error) = &self.settings.error {
            items = items.push(
                container(text(error.clone()))
                    .padding([8, 12])
                    .width(Fill)
                    .style(theme::error_banner),
            );
        }
        if pending {
            items = items.push(text(self.tr("settings-pending", &[])));
        }
        if let Some(notice) = &self.settings.notice {
            items = items.push(
                container(text(notice.clone()))
                    .padding([8, 12])
                    .width(Fill)
                    .style(theme::notice_banner),
            );
        }
        for feature in Feature::ALL {
            let checked = self.settings.draft.enabled(feature);
            let editable = !pending && self.settings.load_error.is_none();
            let toggle = checkbox(checked).label(self.tr(feature_label_key(feature), &[]));
            let toggle = if editable {
                toggle.on_toggle(move |value| Message::SettingsBool(feature, value))
            } else {
                toggle
            };
            items = items.push(toggle);
            items = items.push(text(self.tr(feature_description_key(feature), &[])));
        }
        items.into()
    }

    fn view_placeholder(
        &self,
        component: Component,
        description: &str,
        override_path: Option<&Path>,
    ) -> Element<'_, Message> {
        let editor = self.editors.get(&component);
        let dirty = editor.is_some_and(|editor| editor.dirty)
            || self.draft_render_pending.contains(&component);
        let mut items = column![
            text(self.component_name(component))
                .size(30)
                .font(theme::HEADING_FONT),
            text(description.to_owned())
                .size(14)
                .style(theme::muted_text_style)
        ]
        .spacing(10);

        if let Some(path) = override_path {
            items = items.push(text(
                self.tr("section-override", &[("path", &path.display().to_string())]),
            ));
        }
        if let Some(error) = editor.and_then(|editor| editor.read_error.as_deref()) {
            items = items.push(
                container(text(self.tr("read-error", &[("error", error)])))
                    .padding([8, 12])
                    .width(Fill)
                    .style(theme::error_banner),
            );
        }
        items = items.push(text(if dirty {
            self.tr("dirty", &[])
        } else {
            self.tr("clean", &[])
        }));

        items = items.push(self.view_editor_actions(component, dirty));
        if let Some(state) = self.validation_for(component) {
            items = items.push(text(self.validation_text(state)));
        }
        if let Some(notice) = editor.and_then(|editor| editor.notice.as_deref()) {
            items = items.push(
                container(text(notice.to_owned()))
                    .padding([8, 12])
                    .width(Fill)
                    .style(theme::notice_banner),
            );
        }

        items.into()
    }

    fn view_editor_actions(&self, component: Component, dirty: bool) -> Element<'_, Message> {
        let pending = self.is_pending_operation(component);
        let read_error = self
            .editors
            .get(&component)
            .is_some_and(|editor| editor.read_error.is_some());
        let mut actions = row![
            button(text(self.tr("validate-current", &[])))
                .style(theme::sidebar_button)
                .on_press_maybe((!pending).then_some(Message::ValidateCurrent)),
            button(text(self.tr("apply", &[])))
                .style(theme::primary_button)
                .on_press_maybe(
                    (!pending && dirty && !read_error).then_some(Message::Apply(component)),
                ),
            button(text(self.tr("reload", &[])))
                .style(theme::sidebar_button)
                .on_press_maybe((!pending).then_some(Message::Reload(component))),
        ]
        .spacing(8);
        if component == Component::Ashell {
            actions = actions.push(
                button(text(self.tr("reset-defaults", &[])))
                    .style(theme::danger_button)
                    .on_press_maybe((!pending).then_some(Message::ResetDefaults(component))),
            );
        }
        actions.into()
    }

    fn add_niri_workspace(&mut self) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form {
            form.values.workspaces.push(NiriWorkspace {
                name: String::new(),
                open_on_output: None,
                layout: None,
            });
        }
        self.render_niri_draft();
    }

    fn delete_niri_workspace(&mut self, index: usize) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form
            && index < form.values.workspaces.len()
        {
            form.values.workspaces.remove(index);
            remove_and_shift_row_map(&mut form.raw_workspace_layouts, index);
            remove_and_shift_row_set(&mut form.raw_dirty_workspace_layouts, index);
        }
        self.render_niri_draft();
    }

    fn update_niri_workspace(&mut self, index: usize, field: NiriWorkspaceField, value: &str) {
        if let Some(form) = &mut self.niri_form
            && let Some(workspace) = form.values.workspaces.get_mut(index)
        {
            match field {
                NiriWorkspaceField::Name => workspace.name = value.to_owned(),
                NiriWorkspaceField::OpenOnOutput => {
                    workspace.open_on_output = (!value.is_empty()).then(|| value.to_owned());
                }
            }
        }
        self.render_niri_draft();
    }

    fn update_niri_workspace_layout_text(
        &mut self,
        index: usize,
        field: NiriLayoutField,
        value: &str,
    ) {
        if let Some(form) = &mut self.niri_form {
            form.raw_workspace_layouts
                .insert((index, field), value.to_owned());
            form.raw_dirty_workspace_layouts.insert((index, field));
            self.mark_draft_render_pending(Component::Niri);
        }
    }

    fn apply_niri_workspace_layout_text_now(
        &mut self,
        index: usize,
        field: NiriLayoutField,
        value: &str,
    ) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let NiriForm { values, error, .. } = form;
        let Some(workspace) = values.workspaces.get_mut(index) else {
            return;
        };
        if !update_layout_part_text(&mut workspace.layout, field, value, error, true) {
            return;
        }
        self.render_niri_draft();
    }

    fn update_niri_workspace_layout_bool(
        &mut self,
        index: usize,
        field: NiriLayoutField,
        value: bool,
    ) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let NiriForm { values, error, .. } = form;
        let Some(workspace) = values.workspaces.get_mut(index) else {
            return;
        };
        if !update_layout_part_bool(&mut workspace.layout, field, value, error, true) {
            return;
        }
        self.render_niri_draft();
    }

    fn clear_niri_workspace_layout(&mut self, index: usize) {
        if let Some(form) = &mut self.niri_form {
            form.raw_workspace_layouts
                .retain(|(workspace_index, _), _| *workspace_index != index);
            form.raw_dirty_workspace_layouts
                .retain(|(workspace_index, _)| *workspace_index != index);
            if let Some(workspace) = form.values.workspaces.get_mut(index) {
                workspace.layout = None;
            }
        }
        self.render_niri_draft();
    }

    fn add_niri_window_rule(&mut self) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form {
            form.values.window_rules.push(NiriWindowRule::default());
        }
        self.render_niri_draft();
    }

    fn delete_niri_window_rule(&mut self, index: usize) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form
            && index < form.values.window_rules.len()
        {
            form.values.window_rules.remove(index);
            remove_and_shift_row_map(&mut form.raw_window_rules, index);
            remove_and_shift_row_set(&mut form.raw_dirty_window_rules, index);
        }
        self.render_niri_draft();
    }

    fn update_niri_window_rule_text(
        &mut self,
        index: usize,
        field: NiriWindowRuleField,
        value: &str,
    ) {
        if let Some(form) = &mut self.niri_form {
            form.raw_window_rules
                .insert((index, field), value.to_owned());
            form.raw_dirty_window_rules.insert((index, field));
            self.mark_draft_render_pending(Component::Niri);
        }
    }

    fn apply_niri_window_rule_text_now(
        &mut self,
        index: usize,
        field: NiriWindowRuleField,
        value: &str,
    ) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let NiriForm { values, error, .. } = form;
        if let Some(rule) = values.window_rules.get_mut(index) {
            let text = (!value.is_empty()).then(|| value.to_owned());
            match field {
                NiriWindowRuleField::AppId => rule.app_id = text,
                NiriWindowRuleField::Title => rule.title = text,
                NiriWindowRuleField::OpenOnOutput => rule.open_on_output = text,
                NiriWindowRuleField::OpenOnWorkspace => rule.open_on_workspace = text,
                NiriWindowRuleField::MinWidth => {
                    rule.min_width = parsed_value!(error, parse_optional_u32, value, "min-width");
                }
                NiriWindowRuleField::MinHeight => {
                    rule.min_height = parsed_value!(error, parse_optional_u32, value, "min-height");
                }
                NiriWindowRuleField::MaxWidth => {
                    rule.max_width = parsed_value!(error, parse_optional_u32, value, "max-width");
                }
                NiriWindowRuleField::MaxHeight => {
                    rule.max_height = parsed_value!(error, parse_optional_u32, value, "max-height");
                }
                NiriWindowRuleField::BorderWidth => {
                    rule.border_width =
                        parsed_value!(error, parse_optional_f64, value, "border.width");
                }
                NiriWindowRuleField::BorderActiveColor => rule.border_active_color = text,
                NiriWindowRuleField::BorderInactiveColor => rule.border_inactive_color = text,
                NiriWindowRuleField::BorderUrgentColor => rule.border_urgent_color = text,
                NiriWindowRuleField::FocusRingWidth => {
                    rule.focus_ring_width =
                        parsed_value!(error, parse_optional_f64, value, "focus-ring.width");
                }
                NiriWindowRuleField::FocusRingActiveColor => rule.focus_ring_active_color = text,
                NiriWindowRuleField::FocusRingInactiveColor => {
                    rule.focus_ring_inactive_color = text
                }
                NiriWindowRuleField::FocusRingUrgentColor => rule.focus_ring_urgent_color = text,
                NiriWindowRuleField::TabIndicatorActiveColor => {
                    rule.tab_indicator
                        .get_or_insert_with(Default::default)
                        .active_color = text;
                }
                NiriWindowRuleField::TabIndicatorInactiveColor => {
                    rule.tab_indicator
                        .get_or_insert_with(Default::default)
                        .inactive_color = text;
                }
                NiriWindowRuleField::TabIndicatorUrgentColor => {
                    rule.tab_indicator
                        .get_or_insert_with(Default::default)
                        .urgent_color = text;
                }
                NiriWindowRuleField::DefaultColumnWidth => {
                    rule.default_column_width = parsed_value!(
                        error,
                        parse_rule_size_field,
                        value,
                        "rule.default-column-width"
                    );
                }
                NiriWindowRuleField::DefaultWindowHeight => {
                    rule.default_window_height = parsed_value!(
                        error,
                        parse_rule_size_field,
                        value,
                        "rule.default-window-height"
                    );
                }
                NiriWindowRuleField::DefaultColumnDisplay => {
                    rule.default_column_display = text;
                }
                NiriWindowRuleField::FloatingX => {
                    let parsed = parsed_value!(
                        error,
                        parse_optional_f64,
                        value,
                        "default-floating-position.x"
                    );
                    rule.default_floating_position
                        .get_or_insert_with(Default::default)
                        .x = parsed;
                }
                NiriWindowRuleField::FloatingY => {
                    let parsed = parsed_value!(
                        error,
                        parse_optional_f64,
                        value,
                        "default-floating-position.y"
                    );
                    rule.default_floating_position
                        .get_or_insert_with(Default::default)
                        .y = parsed;
                }
                NiriWindowRuleField::FloatingRelativeTo => {
                    rule.default_floating_position
                        .get_or_insert_with(Default::default)
                        .relative_to = text;
                }
                NiriWindowRuleField::GeometryCornerRadius => {
                    rule.geometry_corner_radius =
                        parsed_value!(error, parse_optional_f64, value, "geometry-corner-radius");
                }
                NiriWindowRuleField::BlockOutFrom => rule.block_out_from = text,
                NiriWindowRuleField::ScrollFactor => {
                    rule.scroll_factor =
                        parsed_value!(error, parse_optional_f64, value, "scroll-factor");
                }
                NiriWindowRuleField::RuleOpacity => {
                    rule.opacity = parsed_value!(error, parse_optional_f64, value, "opacity");
                }
                NiriWindowRuleField::ShadowOffsetX => {
                    let parsed = parsed_value!(error, parse_optional_f64, value, "shadow.offset.x");
                    rule.shadow
                        .get_or_insert_with(Default::default)
                        .offset
                        .get_or_insert_with(Default::default)
                        .x = parsed;
                }
                NiriWindowRuleField::ShadowOffsetY => {
                    let parsed = parsed_value!(error, parse_optional_f64, value, "shadow.offset.y");
                    rule.shadow
                        .get_or_insert_with(Default::default)
                        .offset
                        .get_or_insert_with(Default::default)
                        .y = parsed;
                }
                NiriWindowRuleField::ShadowSoftness => {
                    let parsed = parsed_value!(error, parse_optional_f64, value, "shadow.softness");
                    rule.shadow.get_or_insert_with(Default::default).softness = parsed;
                }
                NiriWindowRuleField::ShadowSpread => {
                    let parsed = parsed_value!(error, parse_optional_f64, value, "shadow.spread");
                    rule.shadow.get_or_insert_with(Default::default).spread = parsed;
                }
                NiriWindowRuleField::ShadowColor => {
                    rule.shadow.get_or_insert_with(Default::default).color = text;
                }
                NiriWindowRuleField::BorderActiveGradient
                | NiriWindowRuleField::BorderInactiveGradient
                | NiriWindowRuleField::BorderUrgentGradient
                | NiriWindowRuleField::FocusRingActiveGradient
                | NiriWindowRuleField::FocusRingInactiveGradient
                | NiriWindowRuleField::FocusRingUrgentGradient
                | NiriWindowRuleField::TabIndicatorActiveGradient
                | NiriWindowRuleField::TabIndicatorInactiveGradient
                | NiriWindowRuleField::TabIndicatorUrgentGradient => {
                    let parsed = match parse_gradient_field(value) {
                        Ok(parsed) => parsed,
                        Err(message) => {
                            *error = Some(message);
                            return;
                        }
                    };
                    match field {
                        NiriWindowRuleField::BorderActiveGradient => {
                            rule.border_active_gradient = parsed;
                        }
                        NiriWindowRuleField::BorderInactiveGradient => {
                            rule.border_inactive_gradient = parsed;
                        }
                        NiriWindowRuleField::BorderUrgentGradient => {
                            rule.border_urgent_gradient = parsed;
                        }
                        NiriWindowRuleField::FocusRingActiveGradient => {
                            rule.focus_ring_active_gradient = parsed;
                        }
                        NiriWindowRuleField::FocusRingInactiveGradient => {
                            rule.focus_ring_inactive_gradient = parsed;
                        }
                        NiriWindowRuleField::FocusRingUrgentGradient => {
                            rule.focus_ring_urgent_gradient = parsed;
                        }
                        NiriWindowRuleField::TabIndicatorActiveGradient => {
                            set_rule_tab_gradient(rule, parsed, 0);
                        }
                        NiriWindowRuleField::TabIndicatorInactiveGradient => {
                            set_rule_tab_gradient(rule, parsed, 1);
                        }
                        NiriWindowRuleField::TabIndicatorUrgentGradient => {
                            set_rule_tab_gradient(rule, parsed, 2);
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            if rule
                .default_floating_position
                .as_ref()
                .is_some_and(|position| {
                    position.x.is_none() && position.y.is_none() && position.relative_to.is_none()
                })
            {
                rule.default_floating_position = None;
            }
            if let Some(shadow) = &mut rule.shadow
                && shadow
                    .offset
                    .as_ref()
                    .is_some_and(|offset| offset.x.is_none() && offset.y.is_none())
            {
                shadow.offset = None;
            }
        }
        self.render_niri_draft();
    }

    fn update_niri_window_rule_bool(
        &mut self,
        index: usize,
        field: NiriWindowRuleField,
        value: bool,
    ) {
        if let Some(form) = &mut self.niri_form
            && let Some(rule) = form.values.window_rules.get_mut(index)
        {
            match field {
                NiriWindowRuleField::OpenMaximized => rule.open_maximized = Some(value),
                NiriWindowRuleField::OpenMaximizedToEdges => {
                    rule.open_maximized_to_edges = Some(value);
                }
                NiriWindowRuleField::OpenFullscreen => rule.open_fullscreen = Some(value),
                NiriWindowRuleField::OpenFloating => rule.open_floating = Some(value),
                NiriWindowRuleField::OpenFocused => rule.open_focused = Some(value),
                NiriWindowRuleField::DrawBorderWithBackground => {
                    rule.draw_border_with_background = Some(value);
                }
                NiriWindowRuleField::ClipToGeometry => rule.clip_to_geometry = Some(value),
                NiriWindowRuleField::BabaIsFloat => rule.baba_is_float = Some(value),
                NiriWindowRuleField::VariableRefreshRate => {
                    rule.variable_refresh_rate = Some(value);
                }
                NiriWindowRuleField::TiledState => rule.tiled_state = Some(value),
                NiriWindowRuleField::ShadowOff => {
                    rule.shadow.get_or_insert_with(Default::default).off = Some(value);
                }
                NiriWindowRuleField::IsActive => rule.is_active = Some(value),
                NiriWindowRuleField::IsFocused => rule.is_focused = Some(value),
                NiriWindowRuleField::IsActiveInColumn => {
                    rule.is_active_in_column = Some(value);
                }
                NiriWindowRuleField::IsFloating => rule.is_floating = Some(value),
                NiriWindowRuleField::IsWindowCastTarget => {
                    rule.is_window_cast_target = Some(value);
                }
                NiriWindowRuleField::IsUrgent => rule.is_urgent = Some(value),
                NiriWindowRuleField::MatchAtStartup => rule.at_startup = Some(value),
                _ => {}
            }
        }
        self.render_niri_draft();
    }

    fn add_niri_window_rule_exclude(&mut self, rule_index: usize) {
        if let Some(form) = &mut self.niri_form
            && let Some(rule) = form.values.window_rules.get_mut(rule_index)
        {
            rule.excludes.push(NiriRuleMatch::default());
        }
        self.render_niri_draft();
    }

    fn delete_niri_window_rule_exclude(&mut self, rule_index: usize, exclude_index: usize) {
        if let Some(form) = &mut self.niri_form
            && let Some(rule) = form.values.window_rules.get_mut(rule_index)
            && exclude_index < rule.excludes.len()
        {
            rule.excludes.remove(exclude_index);
        }
        self.render_niri_draft();
    }

    fn update_niri_window_rule_exclude_text(
        &mut self,
        rule_index: usize,
        exclude_index: usize,
        field: NiriRuleMatchField,
        value: &str,
    ) {
        if let Some(form) = &mut self.niri_form
            && let Some(matched) = form
                .values
                .window_rules
                .get_mut(rule_index)
                .and_then(|rule| rule.excludes.get_mut(exclude_index))
        {
            update_rule_match_text(matched, field, value);
        }
        self.render_niri_draft();
    }

    fn update_niri_window_rule_exclude_bool(
        &mut self,
        rule_index: usize,
        exclude_index: usize,
        field: NiriRuleMatchField,
        value: bool,
    ) {
        if let Some(form) = &mut self.niri_form
            && let Some(matched) = form
                .values
                .window_rules
                .get_mut(rule_index)
                .and_then(|rule| rule.excludes.get_mut(exclude_index))
        {
            update_rule_match_bool(matched, field, value);
        }
        self.render_niri_draft();
    }

    fn add_niri_layer_rule(&mut self) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form {
            form.values.layer_rules.push(NiriLayerRule::default());
        }
        self.render_niri_draft();
    }

    fn delete_niri_layer_rule(&mut self, index: usize) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form
            && index < form.values.layer_rules.len()
        {
            form.values.layer_rules.remove(index);
            remove_and_shift_row_map(&mut form.raw_layer_rules, index);
            remove_and_shift_row_set(&mut form.raw_dirty_layer_rules, index);
        }
        self.render_niri_draft();
    }

    fn update_niri_layer_rule_text(
        &mut self,
        index: usize,
        field: NiriLayerRuleField,
        value: &str,
    ) {
        if let Some(form) = &mut self.niri_form {
            form.raw_layer_rules
                .insert((index, field), value.to_owned());
            form.raw_dirty_layer_rules.insert((index, field));
            self.mark_draft_render_pending(Component::Niri);
        }
    }

    fn apply_niri_layer_rule_text_now(
        &mut self,
        index: usize,
        field: NiriLayerRuleField,
        value: &str,
    ) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let NiriForm { values, error, .. } = form;
        if let Some(rule) = values.layer_rules.get_mut(index) {
            let text = (!value.is_empty()).then(|| value.to_owned());
            match field {
                NiriLayerRuleField::Namespace => rule.namespace = text,
                NiriLayerRuleField::Opacity => {
                    rule.opacity =
                        parsed_value!(error, parse_optional_f64, value, "layer-rule.opacity");
                }
                NiriLayerRuleField::BlockOutFrom => rule.block_out_from = text,
                NiriLayerRuleField::Radius => {
                    rule.geometry_corner_radius = parsed_value!(
                        error,
                        parse_optional_f64,
                        value,
                        "layer-rule.geometry-corner-radius"
                    );
                }
                NiriLayerRuleField::ShadowOffsetX => {
                    let parsed = parsed_value!(
                        error,
                        parse_optional_f64,
                        value,
                        "layer-rule.shadow.offset.x"
                    );
                    rule.shadow
                        .get_or_insert_with(Default::default)
                        .offset
                        .get_or_insert_with(Default::default)
                        .x = parsed;
                }
                NiriLayerRuleField::ShadowOffsetY => {
                    let parsed = parsed_value!(
                        error,
                        parse_optional_f64,
                        value,
                        "layer-rule.shadow.offset.y"
                    );
                    rule.shadow
                        .get_or_insert_with(Default::default)
                        .offset
                        .get_or_insert_with(Default::default)
                        .y = parsed;
                }
                NiriLayerRuleField::ShadowSoftness => {
                    let parsed = parsed_value!(
                        error,
                        parse_optional_f64,
                        value,
                        "layer-rule.shadow.softness"
                    );
                    rule.shadow.get_or_insert_with(Default::default).softness = parsed;
                }
                NiriLayerRuleField::ShadowSpread => {
                    let parsed =
                        parsed_value!(error, parse_optional_f64, value, "layer-rule.shadow.spread");
                    rule.shadow.get_or_insert_with(Default::default).spread = parsed;
                }
                NiriLayerRuleField::ShadowColor => {
                    rule.shadow.get_or_insert_with(Default::default).color = text;
                }
                _ => {}
            }
            if let Some(shadow) = &mut rule.shadow
                && shadow
                    .offset
                    .as_ref()
                    .is_some_and(|offset| offset.x.is_none() && offset.y.is_none())
            {
                shadow.offset = None;
            }
        }
        self.render_niri_draft();
    }

    fn update_niri_layer_rule_bool(
        &mut self,
        index: usize,
        field: NiriLayerRuleField,
        value: bool,
    ) {
        if let Some(form) = &mut self.niri_form
            && let Some(rule) = form.values.layer_rules.get_mut(index)
        {
            match field {
                NiriLayerRuleField::PlaceWithinBackdrop => {
                    rule.place_within_backdrop = Some(value);
                }
                NiriLayerRuleField::BabaIsFloat => rule.baba_is_float = Some(value),
                NiriLayerRuleField::ShadowOff => {
                    rule.shadow.get_or_insert_with(Default::default).off = Some(value);
                }
                NiriLayerRuleField::AtStartup => rule.at_startup = Some(value),
                _ => {}
            }
        }
        self.render_niri_draft();
    }

    fn add_niri_layer_rule_exclude(&mut self, rule_index: usize) {
        if let Some(form) = &mut self.niri_form
            && let Some(rule) = form.values.layer_rules.get_mut(rule_index)
        {
            rule.excludes.push(NiriRuleMatch::default());
        }
        self.render_niri_draft();
    }

    fn delete_niri_layer_rule_exclude(&mut self, rule_index: usize, exclude_index: usize) {
        if let Some(form) = &mut self.niri_form
            && let Some(rule) = form.values.layer_rules.get_mut(rule_index)
            && exclude_index < rule.excludes.len()
        {
            rule.excludes.remove(exclude_index);
        }
        self.render_niri_draft();
    }

    fn update_niri_layer_rule_exclude_text(
        &mut self,
        rule_index: usize,
        exclude_index: usize,
        field: NiriRuleMatchField,
        value: &str,
    ) {
        if let Some(form) = &mut self.niri_form
            && let Some(matched) = form
                .values
                .layer_rules
                .get_mut(rule_index)
                .and_then(|rule| rule.excludes.get_mut(exclude_index))
        {
            update_rule_match_text(matched, field, value);
        }
        self.render_niri_draft();
    }

    fn update_niri_layer_rule_exclude_bool(
        &mut self,
        rule_index: usize,
        exclude_index: usize,
        field: NiriRuleMatchField,
        value: bool,
    ) {
        if let Some(form) = &mut self.niri_form
            && let Some(matched) = form
                .values
                .layer_rules
                .get_mut(rule_index)
                .and_then(|rule| rule.excludes.get_mut(exclude_index))
        {
            update_rule_match_bool(matched, field, value);
        }
        self.render_niri_draft();
    }

    fn update_niri_debug_text(&mut self, key: &str, value: &str) {
        if let Some(form) = &mut self.niri_form {
            let text = (!value.is_empty()).then(|| value.to_owned());
            match key {
                "preview-render" => form.values.debug.preview_render = text,
                "render-drm-device" => form.values.debug.render_drm_device = text,
                "ignore-drm-device" => {
                    form.values.debug.ignored_drm_devices = value
                        .split(',')
                        .map(str::trim)
                        .filter(|item| !item.is_empty())
                        .map(str::to_owned)
                        .collect();
                }
                _ => {}
            }
        }
        self.render_niri_draft();
    }

    fn update_niri_debug(&mut self, key: &str, value: bool) {
        if let Some(form) = &mut self.niri_form {
            form.values.debug.set(key, value);
        }
        self.render_niri_draft();
    }

    fn add_niri_output(&mut self) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form {
            form.values.outputs.push(NiriOutput {
                name: "eDP-1".to_owned(),
                ..NiriOutput::default()
            });
        }
        self.render_niri_draft();
    }

    fn delete_niri_output(&mut self, index: usize) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form
            && index < form.values.outputs.len()
        {
            form.values.outputs.remove(index);
            remove_and_shift_row_map(&mut form.raw_outputs, index);
            remove_and_shift_row_set(&mut form.raw_dirty_outputs, index);
            remove_and_shift_row_map(&mut form.raw_output_layouts, index);
            remove_and_shift_row_set(&mut form.raw_dirty_output_layouts, index);
        }
        self.render_niri_draft();
    }

    fn update_niri_output(&mut self, index: usize, field: NiriOutputField, value: &str) {
        if field.options().is_some() {
            self.apply_niri_output_now(index, field, value);
            return;
        }
        if let Some(form) = &mut self.niri_form {
            form.raw_outputs.insert((index, field), value.to_owned());
            form.raw_dirty_outputs.insert((index, field));
            self.mark_draft_render_pending(Component::Niri);
        }
    }

    fn apply_niri_output_now(&mut self, index: usize, field: NiriOutputField, value: &str) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let NiriForm { values, error, .. } = form;
        let Some(output) = values.outputs.get_mut(index) else {
            return;
        };
        let string = || (!value.is_empty()).then(|| value.to_owned());
        match field {
            NiriOutputField::Name => output.name = value.to_owned(),
            NiriOutputField::Mode => output.mode = string(),
            NiriOutputField::ModeCustom => {}
            NiriOutputField::Scale => {
                output.scale = parsed_value!(error, parse_optional_f64, value, "output.scale");
            }
            NiriOutputField::X => {
                let x = parsed_value!(error, parse_required_i32, value, "output.position.x");
                let mut position = output.position.unwrap_or(NiriPosition { x: 0, y: 0 });
                position.x = x;
                output.position = Some(position);
            }
            NiriOutputField::Y => {
                let y = parsed_value!(error, parse_required_i32, value, "output.position.y");
                let mut position = output.position.unwrap_or(NiriPosition { x: 0, y: 0 });
                position.y = y;
                output.position = Some(position);
            }
            NiriOutputField::Transform => output.transform = string(),
            NiriOutputField::VariableRefreshRate => {
                output.variable_refresh_rate = match value {
                    "always" => Some(NiriVrr::Always),
                    "on-demand" => Some(NiriVrr::OnDemand),
                    "off" | "" => None,
                    _ => {
                        *error = Some("output.variable-refresh-rate is invalid".to_owned());
                        return;
                    }
                };
            }
            NiriOutputField::BackgroundColor => output.background_color = string(),
            NiriOutputField::BackdropColor => output.backdrop_color = string(),
            NiriOutputField::HotCorners => {
                let value = value.trim();
                output.hot_corners = if value.is_empty() {
                    None
                } else if value == "off" {
                    Some(NiriHotCorners {
                        off: true,
                        corners: Vec::new(),
                    })
                } else {
                    Some(NiriHotCorners {
                        off: false,
                        corners: split_list(value),
                    })
                };
            }
            NiriOutputField::Modeline => {
                let tokens = niri::split_argv(value);
                output.modeline = (!tokens.is_empty()).then_some(tokens);
            }
            NiriOutputField::Off => {
                output.off = parsed_value!(error, parse_optional_bool, value, "output.off");
            }
            NiriOutputField::FocusAtStartup => {
                output.focus_at_startup =
                    parsed_value!(error, parse_optional_bool, value, "output.focus-at-startup");
            }
        }
        self.render_niri_draft();
    }

    fn update_niri_output_bool(&mut self, index: usize, field: NiriOutputField, value: bool) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let Some(output) = form.values.outputs.get_mut(index) else {
            return;
        };
        match field {
            NiriOutputField::Off => output.off = Some(value),
            NiriOutputField::FocusAtStartup => output.focus_at_startup = Some(value),
            NiriOutputField::ModeCustom => {
                output.mode_custom = Some(value);
            }
            _ => {}
        }
        self.render_niri_draft();
    }

    fn update_niri_output_layout_text(
        &mut self,
        index: usize,
        field: NiriLayoutField,
        value: &str,
    ) {
        if let Some(form) = &mut self.niri_form {
            form.raw_output_layouts
                .insert((index, field), value.to_owned());
            form.raw_dirty_output_layouts.insert((index, field));
            self.mark_draft_render_pending(Component::Niri);
        }
    }

    fn apply_niri_output_layout_text_now(
        &mut self,
        index: usize,
        field: NiriLayoutField,
        value: &str,
    ) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let NiriForm { values, error, .. } = form;
        let Some(output) = values.outputs.get_mut(index) else {
            return;
        };
        if !update_layout_part_text(&mut output.layout, field, value, error, false) {
            return;
        }
        self.render_niri_draft();
    }

    fn update_niri_output_layout_bool(
        &mut self,
        index: usize,
        field: NiriLayoutField,
        value: bool,
    ) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let NiriForm { values, error, .. } = form;
        let Some(output) = values.outputs.get_mut(index) else {
            return;
        };
        if !update_layout_part_bool(&mut output.layout, field, value, error, false) {
            return;
        }
        self.render_niri_draft();
    }

    fn clear_niri_output_layout(&mut self, index: usize) {
        if let Some(form) = &mut self.niri_form {
            form.raw_output_layouts
                .retain(|(output_index, _), _| *output_index != index);
            form.raw_dirty_output_layouts
                .retain(|(output_index, _)| *output_index != index);
            if let Some(output) = form.values.outputs.get_mut(index) {
                output.layout = None;
            }
        }
        self.render_niri_draft();
    }

    fn niri_output_field(
        &self,
        label: &str,
        value: impl Into<String>,
        index: usize,
        field: NiriOutputField,
    ) -> Element<'_, Message> {
        let value: String = self
            .niri_form
            .as_ref()
            .and_then(|form| form.raw_outputs.get(&(index, field)).cloned())
            .unwrap_or_else(|| value.into());
        if let Some(options) = field.options() {
            let options: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
            let selected = (!value.is_empty()).then_some(value);
            return self.responsive_field(
                self.tr(label, &[]),
                styled_pick_list(options, selected, move |value| {
                    Message::NiriOutputText(index, field, value)
                })
                .width(Fill),
            );
        }
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), &value)
                .on_input(move |value| Message::NiriOutputText(index, field, value))
                .width(Fill),
        )
    }

    fn niri_layout_part_controls<'a>(
        &'a self,
        part: Option<&NiriLayoutPart>,
        workspace: bool,
        raw: Option<&'a BTreeMap<(usize, NiriLayoutField), String>>,
        index: usize,
        text_message: impl Fn(NiriLayoutField, String) -> Message + Copy + 'a,
        bool_message: impl Fn(NiriLayoutField, bool) -> Message + Copy + 'a,
    ) -> Vec<Element<'a, Message>> {
        let mut items = Vec::new();
        for &field in NiriLayoutField::all() {
            if workspace && field.workspace_forbidden() {
                continue;
            }
            if field.is_bool() {
                let checked = part.is_some_and(|part| part.bool_path(field.path()));
                items.push(
                    checkbox(checked)
                        .label(self.tr(field.label(), &[]))
                        .on_toggle(move |value| bool_message(field, value))
                        .into(),
                );
            } else {
                let value = raw
                    .and_then(|raw| raw.get(&(index, field)).cloned())
                    .unwrap_or_else(|| {
                        part.map(|part| part.display_path(field.path()))
                            .unwrap_or_default()
                    });
                items.push(
                    self.responsive_field(
                        self.tr(field.label(), &[]),
                        styled_input(field.placeholder(), &value)
                            .on_input(move |value| text_message(field, value))
                            .width(Fill),
                    ),
                );
            }
        }
        items
    }

    fn add_niri_env(&mut self) {
        if let Some(form) = &mut self.niri_form {
            form.values.environment.push(NiriEnvVar {
                name: "VARIABLE".to_owned(),
                value: String::new(),
            });
        }
        self.render_niri_draft();
    }

    fn delete_niri_env(&mut self, index: usize) {
        if let Some(form) = &mut self.niri_form
            && index < form.values.environment.len()
        {
            form.values.environment.remove(index);
        }
        self.render_niri_draft();
    }

    fn update_niri_env(&mut self, index: usize, field: NiriEnvField, value: &str) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let Some(variable) = form.values.environment.get_mut(index) else {
            return;
        };
        match field {
            NiriEnvField::Name => variable.name = value.to_owned(),
            NiriEnvField::Value => variable.value = value.to_owned(),
        }
        self.render_niri_draft();
    }

    fn add_niri_spawn(&mut self) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form {
            form.values.spawn_at_startup.push(NiriSpawn {
                command: vec!["command".to_owned()],
            });
        }
        self.render_niri_draft();
    }

    fn delete_niri_spawn(&mut self, index: usize) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form
            && index < form.values.spawn_at_startup.len()
        {
            form.values.spawn_at_startup.remove(index);
            remove_and_shift_usize_map(&mut form.raw_spawn, index);
            remove_and_shift_usize_set(&mut form.raw_dirty_spawn, index);
        }
        self.render_niri_draft();
    }

    fn update_niri_spawn(&mut self, index: usize, value: &str) {
        if let Some(form) = &mut self.niri_form {
            form.raw_spawn.insert(index, value.to_owned());
            form.raw_dirty_spawn.insert(index);
            self.mark_draft_render_pending(Component::Niri);
        }
    }

    fn apply_niri_spawn_now(&mut self, index: usize, value: &str) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let Some(spawn) = form.values.spawn_at_startup.get_mut(index) else {
            return;
        };
        spawn.command = split_quoted(value);
        self.render_niri_draft();
    }

    fn niri_env_field(
        &self,
        label: &str,
        value: impl Into<String>,
        index: usize,
        field: NiriEnvField,
    ) -> Element<'_, Message> {
        let value: String = value.into();
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), &value)
                .on_input(move |value| Message::NiriEnvText(index, field, value))
                .width(Fill),
        )
    }

    fn add_niri_bind(&mut self) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form {
            form.values.keybinds.push(NiriKeybind {
                key: "Mod+Return".to_owned(),
                actions: vec![NiriBindAction {
                    name: "spawn".to_owned(),
                    args: vec![NiriBindArg::from("foot")],
                }],
            });
        }
        self.render_niri_draft();
    }

    fn delete_niri_bind(&mut self, index: usize) {
        self.flush_component_draft(Component::Niri);
        if let Some(form) = &mut self.niri_form
            && index < form.values.keybinds.len()
        {
            form.values.keybinds.remove(index);
            remove_and_shift_usize_map(&mut form.raw_bind_actions, index);
            remove_and_shift_usize_set(&mut form.raw_dirty_bind_actions, index);
        }
        self.render_niri_draft();
    }

    fn update_niri_bind_key(&mut self, index: usize, value: &str) {
        if let Some(form) = &mut self.niri_form
            && let Some(bind) = form.values.keybinds.get_mut(index)
        {
            bind.key = value.to_owned();
            self.render_niri_draft();
        }
    }

    fn update_niri_bind_actions(&mut self, index: usize, value: &str) {
        if let Some(form) = &mut self.niri_form {
            form.raw_bind_actions.insert(index, value.to_owned());
            form.raw_dirty_bind_actions.insert(index);
            self.mark_draft_render_pending(Component::Niri);
        }
    }

    fn apply_niri_bind_actions_now(&mut self, index: usize, value: &str) {
        if let Some(form) = &mut self.niri_form
            && let Some(bind) = form.values.keybinds.get_mut(index)
        {
            bind.actions = split_actions(value)
                .into_iter()
                .filter_map(NiriBindArg::parse_action_line)
                .collect();
            self.render_niri_draft();
        }
    }

    fn add_niri_recent_bind(&mut self) {
        if let Some(form) = &mut self.niri_form {
            form.values
                .recent_windows_binds
                .get_or_insert_with(Vec::new)
                .push(NiriRecentWindowBind {
                    key: "Mod+Tab".to_owned(),
                    action: NiriRecentWindowAction::NextWindow,
                    scope: None,
                    filter: NiriRecentWindowFilter::All,
                    allow_inhibiting: true,
                    hotkey_overlay_title: None,
                });
        }
        self.render_niri_draft();
    }

    fn delete_niri_recent_bind(&mut self, index: usize) {
        if let Some(form) = &mut self.niri_form
            && let Some(binds) = form.values.recent_windows_binds.as_mut()
            && index < binds.len()
        {
            binds.remove(index);
        }
        self.render_niri_draft();
    }

    fn move_niri_recent_bind(&mut self, index: usize, direction: i32) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let Some(binds) = form.values.recent_windows_binds.as_mut() else {
            return;
        };
        let target = index as i32 + direction;
        if target < 0 || target as usize >= binds.len() {
            return;
        }
        binds.swap(index, target as usize);
        self.render_niri_draft();
    }

    fn update_niri_recent_bind_text(
        &mut self,
        index: usize,
        field: NiriRecentBindField,
        value: &str,
    ) {
        let Some(form) = &mut self.niri_form else {
            return;
        };
        let NiriForm { values, error, .. } = form;
        let Some(bind) = values
            .recent_windows_binds
            .as_mut()
            .and_then(|binds| binds.get_mut(index))
        else {
            return;
        };
        match field {
            NiriRecentBindField::Key => bind.key = value.to_owned(),
            NiriRecentBindField::Action => match value {
                "next-window" => bind.action = NiriRecentWindowAction::NextWindow,
                "previous-window" => bind.action = NiriRecentWindowAction::PreviousWindow,
                _ => {
                    *error = Some(
                        "recent-windows action must be next-window or previous-window".to_owned(),
                    );
                    return;
                }
            },
            NiriRecentBindField::Scope => match value {
                "default" | "" => bind.scope = None,
                "all" => bind.scope = Some(NiriRecentWindowScope::All),
                "output" => bind.scope = Some(NiriRecentWindowScope::Output),
                "workspace" => bind.scope = Some(NiriRecentWindowScope::Workspace),
                _ => {
                    *error =
                        Some("recent-windows scope must be all, output, or workspace".to_owned());
                    return;
                }
            },
            NiriRecentBindField::Filter => match value {
                "all" => bind.filter = NiriRecentWindowFilter::All,
                "app-id" => bind.filter = NiriRecentWindowFilter::AppId,
                _ => {
                    *error = Some("recent-windows filter must be all or app-id".to_owned());
                    return;
                }
            },
            NiriRecentBindField::TitleMode => match value {
                "default" => bind.hotkey_overlay_title = None,
                "null" => bind.hotkey_overlay_title = Some(None),
                "custom" => {
                    if !matches!(bind.hotkey_overlay_title, Some(Some(_))) {
                        bind.hotkey_overlay_title = Some(Some(String::new()));
                    }
                }
                _ => {
                    *error = Some(
                        "recent-windows title mode must be default, null, or custom".to_owned(),
                    );
                    return;
                }
            },
            NiriRecentBindField::Title => {
                bind.hotkey_overlay_title = (!value.is_empty()).then(|| Some(value.to_owned()));
            }
        }
        self.render_niri_draft();
    }

    fn update_niri_recent_bind_bool(&mut self, index: usize, value: bool) {
        if let Some(form) = &mut self.niri_form
            && let Some(bind) = form
                .values
                .recent_windows_binds
                .as_mut()
                .and_then(|binds| binds.get_mut(index))
        {
            bind.allow_inhibiting = value;
        }
        self.render_niri_draft();
    }

    fn view_validation(&self, id: window::Id) -> Element<'_, Message> {
        let mut items = column![
            text(self.tr("validation-title", &[]))
                .size(22)
                .font(theme::HEADING_FONT)
        ]
        .spacing(10);
        let state = self
            .section
            .component()
            .and_then(|component| self.validation_for(component))
            .or(self.validation.as_ref());
        match state {
            Some(state) => match &state.result {
                Ok(report) if report.is_valid() => {
                    items = items.push(text(self.tr("validate-valid", &[])));
                }
                Ok(report) => {
                    let details = if report.stderr.is_empty() {
                        &report.stdout
                    } else {
                        &report.stderr
                    };
                    items = items.push(text(details.clone()));
                }
                Err(error) => {
                    items = items.push(text(self.tr("validate-error", &[("error", error)])));
                }
            },
            None => items = items.push(text(self.tr("clean", &[]))),
        }
        items = items.push(
            button(text(self.tr("cancel", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::Cancel(id)),
        );
        container(items).padding(24).width(Fill).into()
    }

    fn view_niri_binds(&self, id: window::Id) -> Element<'_, Message> {
        let binds = self
            .niri_form
            .as_ref()
            .map(|form| form.values.keybinds.as_slice())
            .unwrap_or_default();
        let mut items = column![
            text(self.tr("niri-binds", &[]))
                .size(22)
                .font(theme::HEADING_FONT),
            text(self.tr("niri-binds-hint", &[])),
        ]
        .spacing(10);
        for (index, bind) in binds.iter().enumerate() {
            let actions = self
                .niri_form
                .as_ref()
                .and_then(|form| form.raw_bind_actions.get(&index).cloned())
                .unwrap_or_else(|| {
                    bind.actions
                        .iter()
                        .map(|action| {
                            if action.args.is_empty() {
                                action.name.clone()
                            } else {
                                let args = action
                                    .args
                                    .iter()
                                    .map(NiriBindArg::render)
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                format!("{} {args}", action.name)
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("; ")
                });
            items = items.push(
                self.responsive_field(
                    self.tr("niri-bind-key", &[]),
                    row![
                        styled_input("", &bind.key)
                            .on_input(move |value| Message::NiriBindKey(index, value))
                            .width(Fill),
                        button(text(self.tr("delete", &[])))
                            .style(theme::danger_button)
                            .on_press(Message::NiriBindDelete(index)),
                    ]
                    .spacing(8)
                    .width(Fill),
                ),
            );
            items = items.push(
                self.responsive_field(
                    self.tr("niri-bind-actions", &[]),
                    styled_input("", &actions)
                        .on_input(move |value| Message::NiriBindActions(index, value))
                        .width(Fill),
                ),
            );
        }
        items = items.push(
            button(text(self.tr("niri-bind-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::NiriBindAdd),
        );
        items = items.push(
            button(text(self.tr("cancel", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::Cancel(id)),
        );
        scrollable(container(items).padding(24).width(Fill))
            .height(Fill)
            .into()
    }

    fn view_niri_lists(&self, id: window::Id) -> Element<'_, Message> {
        let environment = self
            .niri_form
            .as_ref()
            .map(|form| form.values.environment.as_slice())
            .unwrap_or_default();
        let spawn = self
            .niri_form
            .as_ref()
            .map(|form| form.values.spawn_at_startup.as_slice())
            .unwrap_or_default();
        let recent_binds = self
            .niri_form
            .as_ref()
            .and_then(|form| form.values.recent_windows_binds.as_deref())
            .unwrap_or_default();
        let mut items = column![
            text(self.tr("niri-lists", &[]))
                .size(22)
                .font(theme::HEADING_FONT),
            text(self.tr("niri-environment", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);
        for (index, variable) in environment.iter().enumerate() {
            items = items.push(self.niri_env_field(
                "niri-environment-name",
                &variable.name,
                index,
                NiriEnvField::Name,
            ));
            items = items.push(self.niri_env_field(
                "niri-environment-value",
                &variable.value,
                index,
                NiriEnvField::Value,
            ));
            items = items.push(
                button(text(self.tr("delete", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::NiriEnvDelete(index)),
            );
        }
        items = items.push(
            button(text(self.tr("niri-environment-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::NiriEnvAdd),
        );
        items = items.push(
            text(self.tr("niri-spawn", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (index, entry) in spawn.iter().enumerate() {
            let value = self
                .niri_form
                .as_ref()
                .and_then(|form| form.raw_spawn.get(&index).cloned())
                .unwrap_or_else(|| entry.command.join(" "));
            items = items.push(
                self.responsive_field(
                    self.tr("niri-spawn-command", &[]),
                    row![
                        styled_input("", &value)
                            .on_input(move |value| Message::NiriSpawnText(index, value))
                            .width(Fill),
                        button(text(self.tr("delete", &[])))
                            .style(theme::danger_button)
                            .on_press(Message::NiriSpawnDelete(index)),
                    ]
                    .spacing(8)
                    .width(Fill),
                ),
            );
        }
        items = items.push(
            button(text(self.tr("niri-spawn-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::NiriSpawnAdd),
        );
        items = items.push(
            text(self.tr("niri-recent-binds", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(text(self.tr("niri-recent-binds-hint", &[])));
        for (index, bind) in recent_binds.iter().enumerate() {
            items = items.push(
                text(format!("#{}", index + 1))
                    .size(16)
                    .font(theme::HEADING_FONT),
            );
            items = items.push(
                self.responsive_field(
                    self.tr("niri-recent-bind-key", &[]),
                    styled_input(NiriRecentBindField::Key.placeholder(), &bind.key)
                        .on_input(move |value| {
                            Message::NiriRecentBindText(index, NiriRecentBindField::Key, value)
                        })
                        .width(Fill),
                ),
            );
            for (label, field, selected) in [
                (
                    "niri-recent-bind-action",
                    NiriRecentBindField::Action,
                    bind.action.kdl_name().to_owned(),
                ),
                (
                    "niri-recent-bind-scope",
                    NiriRecentBindField::Scope,
                    bind.scope
                        .map(NiriRecentWindowScope::kdl_name)
                        .unwrap_or("default")
                        .to_owned(),
                ),
                (
                    "niri-recent-bind-filter",
                    NiriRecentBindField::Filter,
                    match bind.filter {
                        NiriRecentWindowFilter::All => "all",
                        NiriRecentWindowFilter::AppId => "app-id",
                    }
                    .to_owned(),
                ),
                (
                    "niri-recent-bind-title-mode",
                    NiriRecentBindField::TitleMode,
                    match &bind.hotkey_overlay_title {
                        None => "default",
                        Some(None) => "null",
                        Some(Some(_)) => "custom",
                    }
                    .to_owned(),
                ),
            ] {
                let options: Vec<String> = field
                    .options()
                    .unwrap_or_default()
                    .iter()
                    .map(|option| (*option).to_owned())
                    .collect();
                let selected = Some(selected);
                items = items.push(
                    self.responsive_field(
                        self.tr(label, &[]),
                        styled_pick_list(options, selected, move |value| {
                            Message::NiriRecentBindText(index, field, value)
                        })
                        .width(Fill),
                    ),
                );
            }
            items = items.push(
                checkbox(bind.allow_inhibiting)
                    .label(self.tr("niri-recent-bind-allow-inhibiting", &[]))
                    .on_toggle(move |value| Message::NiriRecentBindBool(index, value)),
            );
            items = items.push(
                self.responsive_field(
                    self.tr("niri-recent-bind-title", &[]),
                    styled_input(
                        NiriRecentBindField::Title.placeholder(),
                        bind.hotkey_overlay_title
                            .as_ref()
                            .and_then(|title| title.as_deref())
                            .unwrap_or_default(),
                    )
                    .on_input(move |value| {
                        Message::NiriRecentBindText(index, NiriRecentBindField::Title, value)
                    })
                    .width(Fill),
                ),
            );
            items = items.push(
                row![
                    button(text("↑")).on_press(Message::NiriRecentBindMove(index, -1)),
                    button(text("↓")).on_press(Message::NiriRecentBindMove(index, 1)),
                    button(text(self.tr("delete", &[])))
                        .style(theme::danger_button)
                        .on_press(Message::NiriRecentBindDelete(index)),
                ]
                .spacing(8),
            );
        }
        items = items.push(
            button(text(self.tr("niri-recent-bind-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::NiriRecentBindAdd),
        );
        items = items.push(
            button(text(self.tr("cancel", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::Cancel(id)),
        );
        scrollable(container(items).padding(24).width(Fill))
            .height(Fill)
            .into()
    }

    fn view_niri_outputs(&self, id: window::Id) -> Element<'_, Message> {
        let outputs = self
            .niri_form
            .as_ref()
            .map(|form| form.values.outputs.as_slice())
            .unwrap_or_default();
        let mut items = column![
            text(self.tr("niri-outputs", &[]))
                .size(22)
                .font(theme::HEADING_FONT),
            text(self.tr("niri-outputs-hint", &[])),
        ]
        .spacing(10);
        for (index, output) in outputs.iter().enumerate() {
            items = items.push(
                text(format!("#{}", index + 1))
                    .size(16)
                    .font(theme::HEADING_FONT),
            );
            items = items.push(self.niri_output_field(
                "niri-output-name",
                &output.name,
                index,
                NiriOutputField::Name,
            ));
            items = items.push(self.niri_output_field(
                "niri-output-mode",
                output.mode.clone().unwrap_or_default(),
                index,
                NiriOutputField::Mode,
            ));
            items = items.push(self.niri_output_field(
                "niri-output-scale",
                number_text(output.scale),
                index,
                NiriOutputField::Scale,
            ));
            items = items.push(self.niri_output_field(
                "niri-output-x",
                number_text(output.position.map(|position| position.x)),
                index,
                NiriOutputField::X,
            ));
            items = items.push(self.niri_output_field(
                "niri-output-y",
                number_text(output.position.map(|position| position.y)),
                index,
                NiriOutputField::Y,
            ));
            items = items.push(self.niri_output_field(
                "niri-output-transform",
                output.transform.clone().unwrap_or_default(),
                index,
                NiriOutputField::Transform,
            ));
            let vrr = match output.variable_refresh_rate {
                Some(NiriVrr::Always) => "always",
                Some(NiriVrr::OnDemand) => "on-demand",
                None => "",
            };
            items = items.push(self.niri_output_field(
                "niri-output-vrr",
                vrr,
                index,
                NiriOutputField::VariableRefreshRate,
            ));
            for (label, checked, field) in [
                (
                    "niri-output-off",
                    output.off.unwrap_or(false),
                    NiriOutputField::Off,
                ),
                (
                    "niri-output-focus-at-startup",
                    output.focus_at_startup.unwrap_or(false),
                    NiriOutputField::FocusAtStartup,
                ),
                (
                    "niri-output-mode-custom",
                    output.mode_custom.unwrap_or(false),
                    NiriOutputField::ModeCustom,
                ),
            ] {
                items = items.push(
                    checkbox(checked)
                        .label(self.tr(label, &[]))
                        .on_toggle(move |value| Message::NiriOutputBool(index, field, value)),
                );
            }
            for (label, value, field) in [
                (
                    "niri-output-background",
                    output.background_color.clone().unwrap_or_default(),
                    NiriOutputField::BackgroundColor,
                ),
                (
                    "niri-output-backdrop",
                    output.backdrop_color.clone().unwrap_or_default(),
                    NiriOutputField::BackdropColor,
                ),
                (
                    "niri-output-hot-corners",
                    output
                        .hot_corners
                        .as_ref()
                        .map(|hot| {
                            if hot.off {
                                "off".to_owned()
                            } else {
                                hot.corners.join(", ")
                            }
                        })
                        .unwrap_or_default(),
                    NiriOutputField::HotCorners,
                ),
                (
                    "niri-output-modeline",
                    output.modeline.clone().unwrap_or_default().join(" "),
                    NiriOutputField::Modeline,
                ),
            ] {
                items = items.push(self.niri_output_field(label, value, index, field));
            }
            items = items.push(
                text(self.tr("niri-output-layout", &[]))
                    .size(15)
                    .font(theme::HEADING_FONT),
            );
            let raw = self.niri_form.as_ref().map(|form| &form.raw_output_layouts);
            for control in self.niri_layout_part_controls(
                output.layout.as_ref(),
                false,
                raw,
                index,
                move |field, value| Message::NiriOutputLayoutText(index, field, value),
                move |field, value| Message::NiriOutputLayoutBool(index, field, value),
            ) {
                items = items.push(control);
            }
            items = items.push(
                button(text(self.tr("niri-layout-override-clear", &[])))
                    .on_press(Message::NiriOutputLayoutClear(index)),
            );
            items = items.push(
                button(text(self.tr("delete", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::NiriOutputDelete(index)),
            );
        }
        items = items.push(
            button(text(self.tr("niri-output-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::NiriOutputAdd),
        );
        items = items.push(
            button(text(self.tr("cancel", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::Cancel(id)),
        );
        scrollable(container(items).padding(24).width(Fill))
            .height(Fill)
            .into()
    }

    fn view_raffi(&self) -> Element<'_, Message> {
        let Some(form) = &self.raffi_form else {
            return self.view_placeholder(
                Component::Raffi,
                self.tr("section-raffi-desc", &[]).as_str(),
                self.args.raffi_config.as_deref(),
            );
        };
        let general = &form.values.general;
        let dirty = self.is_dirty_for_view(Component::Raffi);
        let mut items = column![
            text(self.component_name(Component::Raffi))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("raffi-general", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);
        if let Some(error) = &form.error {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        if let Some(error) = self
            .editors
            .get(&Component::Raffi)
            .and_then(|editor| editor.read_error.as_deref())
        {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        for (label, options, value, field) in [
            (
                "raffi-theme",
                &["light", "dark"][..],
                general.theme.clone(),
                RaffiField::Theme,
            ),
            (
                "raffi-launch",
                &["auto", "direct"][..],
                general.launch.clone(),
                RaffiField::Launch,
            ),
            (
                "raffi-sort-mode",
                &["hybrid", "frequency", "recency"][..],
                general.sort_mode.clone(),
                RaffiField::SortMode,
            ),
            (
                "raffi-ui-type",
                &["native", "fuzzel"][..],
                general.ui_type.clone(),
                RaffiField::UiType,
            ),
            (
                "raffi-renderer",
                &["auto", "cpu", "gpu"][..],
                general.renderer.clone(),
                RaffiField::Renderer,
            ),
            (
                "raffi-main-view-chips",
                &["name", "keyword", "off"][..],
                general.main_view_chips.clone(),
                RaffiField::MainViewChips,
            ),
            (
                "raffi-clipboard-history",
                &["auto", "cliphist", "copyq", "clipman", "none"][..],
                general.clipboard_history.clone(),
                RaffiField::ClipboardHistory,
            ),
        ] {
            items = items.push(self.raffi_choice_field(label, options, value, field));
        }
        for (label, value, field) in [
            (
                "raffi-font-size",
                number_text(general.font_size),
                RaffiField::FontSize,
            ),
            (
                "raffi-font-family",
                general.font_family.clone().unwrap_or_default(),
                RaffiField::FontFamily,
            ),
            (
                "raffi-window-width",
                number_text(general.window_width),
                RaffiField::WindowWidth,
            ),
            (
                "raffi-window-height",
                number_text(general.window_height),
                RaffiField::WindowHeight,
            ),
            (
                "raffi-padding",
                number_text(general.padding),
                RaffiField::Padding,
            ),
            (
                "raffi-opacity",
                number_text(general.opacity),
                RaffiField::Opacity,
            ),
            (
                "raffi-max-history",
                number_text(general.max_history),
                RaffiField::MaxHistory,
            ),
            (
                "raffi-default-script-shell",
                general.default_script_shell.clone().unwrap_or_default(),
                RaffiField::DefaultScriptShell,
            ),
        ] {
            items = items.push(self.raffi_text_field(label, value, field));
        }
        for (label, checked, field) in [
            (
                "raffi-show-preview",
                general.show_preview.unwrap_or(true),
                RaffiField::ShowPreview,
            ),
            (
                "raffi-close-on-action",
                general.close_on_action.unwrap_or(true),
                RaffiField::CloseOnAction,
            ),
            (
                "raffi-raise-running",
                general.raise_running.unwrap_or(false),
                RaffiField::RaiseRunning,
            ),
            (
                "raffi-no-icons",
                general.no_icons.unwrap_or(false),
                RaffiField::NoIcons,
            ),
            ("raffi-blur", general.blur.unwrap_or(true), RaffiField::Blur),
            (
                "raffi-show-tips",
                general.show_tips.unwrap_or(true),
                RaffiField::ShowTips,
            ),
            (
                "raffi-vim-mode",
                general.vim_mode.unwrap_or(false),
                RaffiField::VimMode,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::RaffiBool(field, value)),
            );
        }
        {
            items = items.push(text(self.tr("raffi-theming-overwrite-notice", &[])));
            items = items.push(
                text(self.tr("raffi-theme-colors", &[]))
                    .size(18)
                    .font(theme::HEADING_FONT),
            );
        }
        for (index, key) in THEME_COLOR_KEYS.iter().enumerate() {
            let value = general
                .theme_colors
                .as_ref()
                .and_then(|colors| theme_color(colors, index))
                .unwrap_or_default();
            items = items.push(self.raffi_text_field(key, value, RaffiField::ThemeColor(index)));
        }
        items = items.push(
            text(self.tr("raffi-preview", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "raffi-preview-font-size",
                number_text(
                    general
                        .preview
                        .as_ref()
                        .and_then(|preview| preview.font_size),
                ),
                RaffiField::PreviewFontSize,
            ),
            (
                "raffi-preview-font-family",
                general
                    .preview
                    .as_ref()
                    .and_then(|preview| preview.font_family.clone())
                    .unwrap_or_default(),
                RaffiField::PreviewFontFamily,
            ),
            (
                "raffi-preview-mono-font",
                general
                    .preview
                    .as_ref()
                    .and_then(|preview| preview.mono_font_family.clone())
                    .unwrap_or_default(),
                RaffiField::PreviewMonoFont,
            ),
            (
                "raffi-preview-width",
                number_text(
                    general
                        .preview
                        .as_ref()
                        .and_then(|preview| preview.width_percent),
                ),
                RaffiField::PreviewWidth,
            ),
        ] {
            items = items.push(self.raffi_text_field(label, value, field));
        }
        items = items.push(
            text(self.tr("raffi-preview-colors", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (index, key) in PREVIEW_COLOR_KEYS.iter().enumerate() {
            let value = general
                .preview
                .as_ref()
                .and_then(|preview| preview.colors.as_ref())
                .and_then(|colors| preview_color(colors, index))
                .unwrap_or_default();
            items = items.push(self.raffi_text_field(key, value, RaffiField::PreviewColor(index)));
        }
        items = items.push(
            text(self.tr("raffi-lists", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "raffi-main-view-entries",
                general
                    .main_view
                    .as_ref()
                    .map(|view| view.entries.join(", "))
                    .unwrap_or_default(),
                RaffiField::MainViewEntries,
            ),
            (
                "raffi-main-view-exclude",
                general
                    .main_view
                    .as_ref()
                    .map(|view| view.exclude.join(", "))
                    .unwrap_or_default(),
                RaffiField::MainViewExclude,
            ),
            (
                "raffi-fallbacks",
                general.fallbacks.join(", "),
                RaffiField::Fallbacks,
            ),
            (
                "raffi-terminal-classes",
                general.terminal_classes.join(", "),
                RaffiField::TerminalClasses,
            ),
        ] {
            items = items.push(self.raffi_text_field(label, value, field));
        }
        items = items.push(
            text(self.tr("raffi-web-searches", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (index, search) in form.values.web_searches.iter().enumerate() {
            let close_on_action = search
                .close_on_action
                .map(|value| value.to_string())
                .unwrap_or_default();
            let fields = [
                ("name", search.name.as_str(), WebSearchField::Name),
                ("keyword", search.keyword.as_str(), WebSearchField::Keyword),
                ("url", search.url.as_str(), WebSearchField::Url),
                (
                    "icon",
                    search.icon.as_deref().unwrap_or_default(),
                    WebSearchField::Icon,
                ),
                (
                    "close_on_action",
                    close_on_action.as_str(),
                    WebSearchField::CloseOnAction,
                ),
            ];
            for (label, value, field) in fields {
                items = items.push(
                    self.responsive_field(
                        label.to_owned(),
                        styled_input(field.placeholder(), value)
                            .on_input(move |value| Message::RaffiWebText(index, field, value))
                            .width(Fill),
                    ),
                );
            }
            items = items.push(
                button(text(self.tr("delete", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::RaffiWebDelete(index)),
            );
        }
        items = items.push(
            button(text(self.tr("raffi-web-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::RaffiWebAdd),
        );
        items = items.push(
            text(self.tr("raffi-addons", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (name, enabled) in &form.addons {
            items = items.push(
                checkbox(*enabled)
                    .label(name.as_str())
                    .on_toggle(move |value| Message::RaffiAddon(name.clone(), value)),
            );
        }
        items = items.push(self.view_editor_actions(Component::Raffi, dirty));
        if let Some(state) = self.validation_for(Component::Raffi)
            && !matches!(&state.result, Ok(report) if report.is_valid())
        {
            items = items.push(
                button(text(self.tr("validation-open", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::OpenValidation),
            );
        }
        items.into()
    }

    fn raffi_text_field(
        &self,
        label: &str,
        value: impl AsRef<str>,
        field: RaffiField,
    ) -> Element<'_, Message> {
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), value.as_ref())
                .on_input(move |value| Message::RaffiText(field, value))
                .width(Fill),
        )
    }

    fn raffi_choice_field(
        &self,
        label: &str,
        options: &[&str],
        value: Option<String>,
        field: RaffiField,
    ) -> Element<'_, Message> {
        let options: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
        self.responsive_field(
            self.tr(label, &[]),
            styled_pick_list(options, value, move |value| {
                Message::RaffiChoice(field, value)
            })
            .width(Fill),
        )
    }

    fn view_apps(&self) -> Element<'_, Message> {
        let loading = self.apps_loading();
        let Some(cache) = self.apps_cache.as_ref() else {
            let mut items = column![
                text(self.tr("section-apps-title", &[]))
                    .size(30)
                    .font(theme::HEADING_FONT),
                text(self.tr("apps-common", &[]))
                    .size(18)
                    .font(theme::HEADING_FONT),
            ]
            .spacing(10);
            if loading {
                items = items.push(text(self.tr("apps-loading", &[])));
            }
            return scrollable(items).height(Fill).into();
        };
        let busy = loading || self.apps_write_pending.is_some();
        let mut items = column![
            text(self.tr("section-apps-title", &[]))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("apps-common", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);
        if loading {
            items = items.push(text(self.tr("apps-loading", &[])));
        }
        for (index, (role, _)) in ROLES.iter().enumerate() {
            let role_row = cache.roles.get(index);
            let current = role_row.and_then(|row| row.current.as_ref());
            let options = role_row.map_or(&[][..], |row| row.options.as_ref());
            let control: Element<'_, Message> = if busy {
                text(current.cloned().unwrap_or_else(|| "-".to_owned())).into()
            } else {
                styled_pick_list(options, current, move |desktop| {
                    Message::AppsSetRole(index, desktop)
                })
                .width(Fill)
                .into()
            };
            let control_row = row![
                control,
                button(text(self.tr("apps-reset", &[])))
                    .style(theme::danger_button)
                    .on_press_maybe((!busy).then_some(Message::AppsResetRole(index))),
            ]
            .spacing(8)
            .width(Fill);
            items = items
                .push(self.responsive_field(self.tr(&format!("apps-{role}"), &[]), control_row));
        }
        items = items.push(
            text(self.tr("apps-advanced", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            styled_input("application/pdf", &self.apps_search)
                .on_input(Message::AppsSearch)
                .width(Fill),
        );
        items = items.push(text(self.tr("apps-advanced-hint", &[])));

        let (start, end, pages, page) = cache.page_slice(self.apps_page);
        for &row_index in cache.filtered.get(start..end).unwrap_or_default() {
            let row = &cache.mime_rows[row_index];
            let mime_for_set = row.mime.clone();
            let mime_for_reset = row.mime.clone();
            let control: Element<'_, Message> = if busy {
                text(row.current.clone().unwrap_or_else(|| "-".to_owned())).into()
            } else {
                styled_pick_list(row.options.as_ref(), row.current.as_ref(), move |desktop| {
                    Message::AppsSetType(mime_for_set.clone(), desktop)
                })
                .width(Fill)
                .into()
            };
            let control_row = row![
                control,
                button(text(self.tr("apps-unset", &[])))
                    .style(theme::danger_button)
                    .on_press_maybe((!busy).then_some(Message::AppsResetType(mime_for_reset))),
            ]
            .spacing(8)
            .width(Fill);
            if self.layout_mode() == LayoutMode::Narrow {
                items = items.push(
                    column![text(row.mime.as_str()), control_row]
                        .spacing(4)
                        .width(Fill),
                );
            } else {
                items = items.push(
                    row![
                        text(row.mime.as_str()).width(Length::Fixed(260.0)),
                        control_row,
                    ]
                    .spacing(8),
                );
            }
        }
        if cache.filtered.is_empty() {
            items = items.push(text(self.tr("apps-no-matches", &[])));
        } else {
            items = items.push(
                row![
                    button(text(self.tr("apps-page-prev", &[])))
                        .style(theme::sidebar_button)
                        .on_press_maybe((page > 0).then_some(Message::AppsPrevPage)),
                    text(self.tr(
                        "apps-page",
                        &[
                            ("page", &(page + 1).to_string()),
                            ("pages", &pages.to_string()),
                        ],
                    )),
                    button(text(self.tr("apps-page-next", &[])))
                        .style(theme::sidebar_button)
                        .on_press_maybe(((page + 1) < pages).then_some(Message::AppsNextPage),),
                ]
                .spacing(8),
            );
        }
        if let Some(error) = &self.apps_error {
            items = items.push(text(self.tr("apps-error", &[("error", error.as_str())])));
        }
        if let Some(notice) = &self.apps_notice {
            items = items.push(text(notice));
        }
        scrollable(items).height(Fill).into()
    }

    fn awww_resize_control(&self) -> Element<'_, Message> {
        let mut items = column![
            self.responsive_field(
                self.tr("awww-resize", &[]),
                styled_pick_list(
                    ResizeMode::ALL,
                    Some(self.awww_resize()),
                    Message::AwwwResize,
                )
                .width(Fill),
            ),
            text(self.tr("awww-resize-help", &[]))
                .size(12)
                .style(theme::muted_text_style),
        ]
        .spacing(4)
        .width(Fill);
        if let Some(error) = &self.awww_resize_error {
            items = items.push(text(
                self.tr("awww-resize-save-error", &[("error", error.as_str())]),
            ));
        }
        items.into()
    }

    fn view_awww(&self) -> Element<'_, Message> {
        let current = self
            .niri_form
            .as_ref()
            .and_then(|form| niri::wallpaper::image(&form.values));
        let mut items = column![
            text(self.component_name(Component::Awww))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("awww-wallpaper", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);
        if let Some(current) = current {
            items = items.push(text(self.tr("awww-current", &[("path", current.as_str())])));
        }
        items = items.push(
            self.responsive_field(
                self.tr("awww-image", &[]),
                row![
                    styled_input("/path/to/wallpaper.jpg", &self.awww_path)
                        .on_input(Message::AwwwPath)
                        .width(Fill),
                    button(text(self.tr("awww-browse", &[])))
                        .style(theme::sidebar_button)
                        .on_press(Message::AwwwBrowse),
                ]
                .spacing(8)
                .width(Fill),
            ),
        );
        items = items.push(self.awww_resize_control());
        let pending = self.is_pending_operation(Component::Niri)
            || self.is_pending_operation(Component::Awww);
        items = items.push(
            row![
                button(text(self.tr("awww-apply", &[])))
                    .style(theme::primary_button)
                    .on_press_maybe((!pending).then_some(Message::AwwwApply)),
                button(text(self.tr("awww-remove", &[])))
                    .style(theme::danger_button)
                    .on_press_maybe((!pending).then_some(Message::AwwwRemove)),
            ]
            .spacing(8),
        );
        if let Some(error) = &self.awww_error {
            items = items.push(text(self.tr("awww-error", &[("error", error.as_str())])));
        }
        if let Some(notice) = &self.awww_notice {
            items = items.push(text(notice));
        }
        items.into()
    }

    fn view_awww_session(&self) -> Element<'_, Message> {
        let pending =
            self.is_pending_operation(Component::AwwwSession) || self.has_pending_awww_session();
        let image_control: Element<'_, Message> = if self.layout_mode() == LayoutMode::Narrow {
            column![
                styled_input("/path/to/wallpaper.jpg", &self.awww_session_path)
                    .on_input(Message::AwwwSessionPath)
                    .width(Fill),
                button(text(self.tr("awww-session-browse", &[])))
                    .style(theme::sidebar_button)
                    .on_press(Message::AwwwSessionBrowse),
            ]
            .spacing(6)
            .into()
        } else {
            row![
                styled_input("/path/to/wallpaper.jpg", &self.awww_session_path)
                    .on_input(Message::AwwwSessionPath)
                    .width(Fill),
                button(text(self.tr("awww-session-browse", &[])))
                    .style(theme::sidebar_button)
                    .on_press(Message::AwwwSessionBrowse),
            ]
            .spacing(8)
            .into()
        };
        let mut items = column![
            text(self.component_name(Component::AwwwSession))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("awww-session-subtitle", &[])),
            text(self.tr("awww-session-image", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
            image_control,
            self.awww_resize_control(),
            button(text(self.tr("awww-session-apply", &[])))
                .style(theme::primary_button)
                .on_press_maybe((!pending).then_some(Message::AwwwSessionApply)),
        ]
        .spacing(10);
        if let Some(error) = &self.awww_session_error {
            items = items.push(text(
                self.tr("awww-session-error", &[("error", error.as_str())]),
            ));
        }
        if let Some(notice) = &self.awww_session_notice {
            items = items.push(text(notice));
        }
        items.into()
    }

    fn view_awww_picker(&self, id: window::Id) -> Element<'_, Message> {
        let cancel = || {
            button(text(self.tr("cancel", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::Cancel(id))
        };
        let Some(state) = self.awww_pickers.get(&id) else {
            return container(cancel()).padding(20).width(Fill).into();
        };
        let mut items = column![
            text(self.tr("awww-browse-title", &[]))
                .size(22)
                .font(theme::HEADING_FONT),
            text(state.dir.display().to_string()),
        ]
        .spacing(8);
        if let Some(parent) = state.dir.parent() {
            items = items.push(
                button(text(".."))
                    .style(theme::sidebar_button)
                    .width(Fill)
                    .on_press(Message::AwwwPickerEnter(id, parent.to_path_buf())),
            );
        }
        let mut listing = column![].spacing(4);
        for entry in &state.entries {
            let label = entry.file_name().map_or_else(
                || entry.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            let is_dir = state.dirs.contains(entry);
            let label = if is_dir { format!("{label}/") } else { label };
            let message = if is_dir {
                Message::AwwwPickerEnter(id, entry.clone())
            } else {
                Message::AwwwPickerPick(id, entry.clone())
            };
            listing = listing.push(
                button(text(label))
                    .style(theme::sidebar_button)
                    .width(Fill)
                    .on_press(message),
            );
        }
        items = items.push(scrollable(listing).height(Fill));
        items = items.push(cancel());
        container(items).padding(20).width(Fill).height(Fill).into()
    }

    fn view_stasis(&self) -> Element<'_, Message> {
        let Some(form) = &self.stasis_form else {
            return self.view_placeholder(
                Component::Stasis,
                self.tr("section-stasis-desc", &[]).as_str(),
                self.args.stasis_config.as_deref(),
            );
        };
        let defaults = &form.values.default;
        let dirty = self.is_dirty_for_view(Component::Stasis);
        let mut items = column![
            text(self.component_name(Component::Stasis))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("stasis-idle", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);
        if let Some(error) = &form.error {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        if let Some(error) = self
            .editors
            .get(&Component::Stasis)
            .and_then(|editor| editor.read_error.as_deref())
        {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        for item in self.stasis_defaults_fields(StasisTarget::Default, defaults) {
            items = items.push(item);
        }
        items = items.push(
            text(self.tr("stasis-profiles", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        if form.values.profiles.is_empty() {
            items = items.push(text(self.tr("stasis-profiles-empty", &[])));
        } else {
            for (name, profile) in &form.values.profiles {
                let selected = form.selected_profile.as_deref() == Some(name.as_str());
                let state_label = if selected {
                    self.tr("stasis-profile-selected", &[])
                } else {
                    self.tr("stasis-profile-select", &[])
                };
                let select_button = button(text(state_label))
                    .style(if selected {
                        theme::primary_button
                    } else {
                        theme::sidebar_button
                    })
                    .on_press(Message::StasisProfileSelect(name.clone()));
                let delete_button = button(text(self.tr("delete", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::StasisProfileDelete(name.clone()));
                items = items.push(
                    container(
                        row![
                            text(name.clone()),
                            text(profile.mode.clone().unwrap_or_else(|| "-".to_owned())),
                            select_button,
                            delete_button,
                        ]
                        .spacing(8),
                    )
                    .padding(4),
                );
            }
        }
        items = items.push(
            button(text(self.tr("stasis-profile-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::StasisProfileAdd),
        );
        if let Some((name, profile)) = form
            .selected_profile
            .as_ref()
            .and_then(|name| form.values.profiles.get_key_value(name))
        {
            let name = name.clone();
            items = items.push(
                text(format!(
                    "{}: {}",
                    self.tr("stasis-profile-editor", &[]),
                    name
                ))
                .size(15)
                .font(theme::HEADING_FONT),
            );
            items = items.push(
                self.responsive_field(
                    self.tr("stasis-profile-name", &[]),
                    row![
                        styled_input("e.g. gaming", &form.profile_name)
                            .on_input(Message::StasisProfileName)
                            .on_submit(Message::StasisProfileRename)
                            .width(Fill),
                        button(text(self.tr("stasis-profile-rename", &[])))
                            .style(theme::primary_button)
                            .on_press(Message::StasisProfileRename),
                    ]
                    .spacing(8)
                    .width(Fill),
                ),
            );
            let mode_options = vec!["overlay".to_owned(), "fresh".to_owned()];
            items = items.push(
                self.responsive_field(
                    self.tr("stasis-profile-mode", &[]),
                    styled_pick_list(mode_options, profile.mode.clone(), move |value| {
                        Message::StasisProfileMode(value)
                    })
                    .width(Fill),
                ),
            );
            for item in self.stasis_defaults_fields(StasisTarget::Profile, &profile.values) {
                items = items.push(item);
            }
        }
        items = items.push(self.view_editor_actions(Component::Stasis, dirty));
        if let Some(state) = self.validation_for(Component::Stasis)
            && !matches!(&state.result, Ok(report) if report.is_valid())
        {
            items = items.push(
                button(text(self.tr("validation-open", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::OpenValidation),
            );
        }
        items.into()
    }

    fn stasis_defaults_fields(
        &self,
        target: StasisTarget,
        defaults: &StasisDefaults,
    ) -> Vec<Element<'_, Message>> {
        let mut items = Vec::new();
        for (label, checked, field) in [
            (
                "stasis-loginctl",
                defaults.enable_loginctl_integration.unwrap_or(true),
                StasisField::EnableLoginctlIntegration,
            ),
            (
                "stasis-dbus-inhibit",
                defaults.enable_dbus_inhibit.unwrap_or(true),
                StasisField::EnableDbusInhibit,
            ),
            (
                "stasis-monitor-gamepad",
                defaults.monitor_gamepad.unwrap_or(true),
                StasisField::MonitorGamepad,
            ),
            (
                "stasis-monitor-games",
                defaults.monitor_games.unwrap_or(true),
                StasisField::MonitorGames,
            ),
            (
                "stasis-monitor-media",
                defaults.monitor_media.unwrap_or(true),
                StasisField::MonitorMedia,
            ),
            (
                "stasis-ignore-remote-media",
                defaults.ignore_remote_media.unwrap_or(true),
                StasisField::IgnoreRemoteMedia,
            ),
            (
                "stasis-pause-on-lid",
                defaults.pause_on_lid_close.unwrap_or(true),
                StasisField::PauseOnLidClose,
            ),
            (
                "stasis-notify-on-unpause",
                defaults.notify_on_unpause.unwrap_or(true),
                StasisField::NotifyOnUnpause,
            ),
            (
                "stasis-notify-before-action",
                defaults.notify_before_action.unwrap_or(true),
                StasisField::NotifyBeforeAction,
            ),
        ] {
            items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| target.boolean(field, value))
                    .into(),
            );
        }
        items.push(self.stasis_text_field_for(
            target,
            "stasis-debounce",
            number_text(defaults.debounce_seconds),
            StasisField::DebounceSeconds,
        ));
        items.push(
            text(self.tr("stasis-lid", &[]))
                .size(18)
                .font(theme::HEADING_FONT)
                .into(),
        );
        for (label, value, field) in [
            (
                "stasis-lid-close",
                defaults.lid_close_action.clone().unwrap_or_default(),
                StasisField::LidCloseAction,
            ),
            (
                "stasis-lid-open",
                defaults.lid_open_action.clone().unwrap_or_default(),
                StasisField::LidOpenAction,
            ),
        ] {
            items.push(self.stasis_text_field_for(target, label, value, field));
        }
        items.push(
            text(self.tr("stasis-power", &[]))
                .size(18)
                .font(theme::HEADING_FONT)
                .into(),
        );
        items.push(
            checkbox(defaults.low_power_when_idle.unwrap_or(false))
                .label(self.tr("stasis-low-power", &[]))
                .on_toggle(move |value| target.boolean(StasisField::LowPowerWhenIdle, value))
                .into(),
        );
        items.push(self.stasis_text_field_for(
            target,
            "stasis-low-power-timeout",
            number_text(defaults.low_power_when_idle_timeout),
            StasisField::LowPowerTimeout,
        ));
        items.push(self.stasis_text_field_for(
            target,
            "stasis-pre-suspend",
            defaults.pre_suspend_command.clone().unwrap_or_default(),
            StasisField::PreSuspendCommand,
        ));
        items.push(self.stasis_text_field_for(
            target,
            "stasis-prepare-sleep",
            defaults.prepare_sleep_command.clone().unwrap_or_default(),
            StasisField::PrepareSleepCommand,
        ));
        items.push(self.stasis_text_field_for(
            target,
            "stasis-notification-icon",
            defaults.notification_icon.clone().unwrap_or_default(),
            StasisField::NotificationIcon,
        ));
        items.push(
            text(self.tr("stasis-lists", &[]))
                .size(18)
                .font(theme::HEADING_FONT)
                .into(),
        );
        for kind in [
            StasisListKind::GameBlacklist,
            StasisListKind::ExtraGames,
            StasisListKind::MediaBlacklist,
            StasisListKind::InhibitApps,
            StasisListKind::SuspendInhibitApps,
            StasisListKind::SuspendInhibitMedia,
        ] {
            items.push(self.view_stasis_list(target, kind, defaults));
        }
        items.push(
            text(self.tr("stasis-actions", &[]))
                .size(18)
                .font(theme::HEADING_FONT)
                .into(),
        );
        for scope in [
            StasisActionScope::Default,
            StasisActionScope::Ac,
            StasisActionScope::Battery,
        ] {
            let actions = scope.actions(defaults).unwrap_or(&[]);
            items.push(self.view_stasis_actions(target, scope, actions));
        }
        items
    }

    fn stasis_text_field_for(
        &self,
        target: StasisTarget,
        label: &str,
        value: impl Into<String>,
        field: StasisField,
    ) -> Element<'_, Message> {
        let value: String = value.into();
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), &value)
                .on_input(move |value| target.text(field, value))
                .width(Fill),
        )
    }

    fn view_stasis_list(
        &self,
        target: StasisTarget,
        kind: StasisListKind,
        defaults: &StasisDefaults,
    ) -> Element<'_, Message> {
        let items = kind.items(defaults).cloned().unwrap_or_default();
        let mut section = column![
            text(self.tr(kind.label_key(), &[]))
                .size(15)
                .font(theme::HEADING_FONT)
        ]
        .spacing(6);
        for (index, pattern) in items.iter().enumerate() {
            let value = pattern.render_text();
            let input = styled_input("literal or r\"regex\"", &value)
                .on_input(move |value| target.list_text(kind, index, value))
                .width(Fill);
            let delete = button(text(self.tr("delete", &[])))
                .style(theme::danger_button)
                .on_press(target.list_delete(kind, index));
            let row: Element<'_, Message> = if self.layout_mode() == LayoutMode::Narrow {
                column![input, delete].spacing(6).into()
            } else {
                row![input, delete].spacing(8).into()
            };
            section = section.push(row);
        }
        section = section.push(
            button(text(self.tr("stasis-list-add", &[])))
                .style(theme::primary_button)
                .on_press(target.list_add(kind)),
        );
        section.into()
    }

    fn view_stasis_actions(
        &self,
        target: StasisTarget,
        scope: StasisActionScope,
        actions: &[StasisAction],
    ) -> Element<'_, Message> {
        let mut section = column![
            text(self.tr(scope.heading_key(), &[]))
                .size(15)
                .font(theme::HEADING_FONT)
        ]
        .spacing(6);
        for (index, action) in actions.iter().enumerate() {
            let mut card = column![
                self.responsive_field(
                    self.tr("stasis-action-name", &[]),
                    row![
                        styled_input("startup, dpms, custom_name", &action.name)
                            .on_input(move |value| {
                                target.action_text(scope, index, StasisActionField::Name, value)
                            })
                            .width(Fill),
                        button(text(self.tr("delete", &[])))
                            .style(theme::danger_button)
                            .on_press(target.action_delete(scope, index)),
                    ]
                    .spacing(8)
                    .width(Fill),
                )
            ]
            .spacing(4);
            for field in [
                StasisActionField::Timeout,
                StasisActionField::Command,
                StasisActionField::ResumeCommand,
                StasisActionField::Notification,
                StasisActionField::NotificationIcon,
                StasisActionField::NotifySecondsBefore,
            ] {
                let value = field.value(action);
                card = card.push(
                    self.responsive_field(
                        self.tr(field.label_key(), &[]),
                        styled_input(field.placeholder(), &value)
                            .on_input(move |value| target.action_text(scope, index, field, value))
                            .width(Fill),
                    ),
                );
            }
            section = section.push(container(card).padding(8));
        }
        section = section.push(
            button(text(self.tr("stasis-action-add", &[])))
                .style(theme::primary_button)
                .on_press(target.action_add(scope)),
        );
        section.into()
    }

    fn view_veila(&self) -> Element<'_, Message> {
        let Some(form) = &self.veila_form else {
            return self.view_placeholder(
                Component::Veila,
                self.tr("section-veila-desc", &[]).as_str(),
                self.args.veila_config.as_deref(),
            );
        };
        let values = &form.values;
        let lock = values.lock.as_ref();
        let idle = values.idle.as_ref();
        let battery = values.battery.as_ref();
        let fingerprint = values.fingerprint.as_ref();
        let weather = values.weather.as_ref();
        let dirty = self.is_dirty_for_view(Component::Veila);
        let mut items = column![
            text(self.component_name(Component::Veila))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("veila-theme", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);
        if let Some(error) = &form.error {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        if let Some(error) = self
            .editors
            .get(&Component::Veila)
            .and_then(|editor| editor.read_error.as_deref())
        {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        items = items.push(text(self.tr("veila-theming-overwrite-notice", &[])));
        items = items.push(self.veila_text_field(
            "veila-theme-name",
            values.theme.as_deref().unwrap_or_default(),
            VeilaField::Theme,
        ));
        items = items.push(
            text(self.tr("veila-lock", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, checked, field) in [
            (
                "veila-lock-auto-reload",
                lock.and_then(|lock| lock.auto_reload_config)
                    .unwrap_or(true),
                VeilaField::LockAutoReload,
            ),
            (
                "veila-lock-log-to-file",
                lock.and_then(|lock| lock.log_to_file).unwrap_or(true),
                VeilaField::LockLogToFile,
            ),
            (
                "veila-lock-hide-cursor",
                lock.and_then(|lock| lock.hide_cursor).unwrap_or(false),
                VeilaField::LockHideCursor,
            ),
            (
                "veila-lock-allow-empty-password",
                lock.and_then(|lock| lock.allow_empty_password)
                    .unwrap_or(false),
                VeilaField::LockAllowEmptyPassword,
            ),
            (
                "veila-lock-power-off-secondary",
                lock.and_then(|lock| lock.power_off_secondary_outputs)
                    .unwrap_or(false),
                VeilaField::LockPowerOffSecondary,
            ),
            (
                "veila-lock-suspend-only-on-battery",
                lock.and_then(|lock| lock.suspend_only_on_battery)
                    .unwrap_or(false),
                VeilaField::LockSuspendOnlyOnBattery,
            ),
            (
                "veila-lock-skip-suspend-media",
                lock.and_then(|lock| lock.skip_suspend_while_media_playing)
                    .unwrap_or(false),
                VeilaField::LockSkipSuspendWhileMedia,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::VeilaBool(field, value)),
            );
        }
        for (label, value, field) in [
            (
                "veila-lock-acquire-timeout",
                number_text(lock.and_then(|lock| lock.acquire_timeout_seconds)),
                VeilaField::LockAcquireTimeout,
            ),
            (
                "veila-lock-auto-reload-debounce",
                number_text(lock.and_then(|lock| lock.auto_reload_debounce_ms)),
                VeilaField::LockAutoReloadDebounce,
            ),
            (
                "veila-lock-log-file-path",
                lock.and_then(|lock| lock.log_file_path.clone())
                    .unwrap_or_default(),
                VeilaField::LockLogFilePath,
            ),
            (
                "veila-lock-auth-backoff-base",
                number_text(lock.and_then(|lock| lock.auth_backoff_base_ms)),
                VeilaField::LockAuthBackoffBase,
            ),
            (
                "veila-lock-auth-backoff-max",
                number_text(lock.and_then(|lock| lock.auth_backoff_max_seconds)),
                VeilaField::LockAuthBackoffMax,
            ),
            (
                "veila-lock-screen-off-seconds",
                number_text(lock.and_then(|lock| lock.screen_off_seconds)),
                VeilaField::LockScreenOffSeconds,
            ),
            (
                "veila-lock-suspend-seconds",
                number_text(lock.and_then(|lock| lock.suspend_seconds)),
                VeilaField::LockSuspendSeconds,
            ),
            (
                "veila-lock-avatar-path",
                lock.and_then(|lock| lock.avatar_path.clone())
                    .unwrap_or_default(),
                VeilaField::LockAvatarPath,
            ),
        ] {
            items = items.push(self.veila_text_field(label, value, field));
        }
        items = items.push(
            text(self.tr("veila-idle", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, checked, field) in [
            (
                "veila-idle-enabled",
                idle.and_then(|idle| idle.enabled).unwrap_or(false),
                VeilaField::IdleEnabled,
            ),
            (
                "veila-idle-lock-before-sleep",
                idle.and_then(|idle| idle.lock_before_sleep).unwrap_or(true),
                VeilaField::IdleLockBeforeSleep,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::VeilaBool(field, value)),
            );
        }
        items = items.push(self.veila_text_field(
            "veila-idle-lock-after",
            number_text(idle.and_then(|idle| idle.lock_after_seconds)),
            VeilaField::IdleLockAfterSeconds,
        ));
        items = items.push(
            text(self.tr("veila-battery", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            checkbox(battery.and_then(|battery| battery.enabled).unwrap_or(true))
                .label(self.tr("veila-battery-enabled", &[]))
                .on_toggle(|value| Message::VeilaBool(VeilaField::BatteryEnabled, value)),
        );
        items = items.push(self.veila_text_field(
            "veila-battery-refresh",
            number_text(battery.and_then(|battery| battery.refresh_seconds)),
            VeilaField::BatteryRefreshSeconds,
        ));
        items = items.push(
            text(self.tr("veila-fingerprint", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            checkbox(
                fingerprint
                    .and_then(|fingerprint| fingerprint.enabled)
                    .unwrap_or(true),
            )
            .label(self.tr("veila-fingerprint-enabled", &[]))
            .on_toggle(|value| Message::VeilaBool(VeilaField::FingerprintEnabled, value)),
        );
        items = items.push(self.veila_text_field(
            "veila-fingerprint-max-failed",
            number_text(fingerprint.and_then(|fingerprint| fingerprint.max_failed_attempts)),
            VeilaField::FingerprintMaxFailed,
        ));
        items = items.push(
            text(self.tr("veila-weather", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            checkbox(weather.and_then(|weather| weather.enabled).unwrap_or(false))
                .label(self.tr("veila-weather-enabled", &[]))
                .on_toggle(|value| Message::VeilaBool(VeilaField::WeatherEnabled, value)),
        );
        for (label, value, field) in [
            (
                "veila-weather-location",
                weather
                    .and_then(|weather| weather.location.clone())
                    .unwrap_or_default(),
                VeilaField::WeatherLocation,
            ),
            (
                "veila-weather-latitude",
                number_text(weather.and_then(|weather| weather.latitude)),
                VeilaField::WeatherLatitude,
            ),
            (
                "veila-weather-longitude",
                number_text(weather.and_then(|weather| weather.longitude)),
                VeilaField::WeatherLongitude,
            ),
            (
                "veila-weather-refresh",
                number_text(weather.and_then(|weather| weather.refresh_minutes)),
                VeilaField::WeatherRefreshMinutes,
            ),
        ] {
            items = items.push(self.veila_text_field(label, value, field));
        }
        items = items.push(self.veila_choice_field(
            "veila-weather-unit",
            &["celsius", "fahrenheit"],
            weather.and_then(|weather| weather.unit.clone()),
            VeilaField::WeatherUnit,
        ));
        let json = &form.json;
        macro_rules! position_rows {
            ($json:expr, $base:literal) => {{
                items = items.push(self.veila_path_choice(
                    "veila-field-halign",
                    concat!($base, ".halign"),
                    VEILA_HORIZONTAL_ALIGN,
                    $json,
                ));
                items = items.push(self.veila_path_choice(
                    "veila-field-valign",
                    concat!($base, ".valign"),
                    VEILA_VERTICAL_ALIGN,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-x",
                    concat!($base, ".x"),
                    "0",
                    VeilaField::PathI16,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-y",
                    concat!($base, ".y"),
                    "0",
                    VeilaField::PathI16,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-relative-to",
                    concat!($base, ".relative_to"),
                    "input",
                    VeilaField::PathText,
                    $json,
                ));
            }};
        }
        macro_rules! now_playing_text_group {
            ($json:expr, $base:literal, $heading:literal) => {{
                items = items.push(
                    text(self.tr($heading, &[]))
                        .size(15)
                        .font(theme::HEADING_FONT),
                );
                items = items.push(self.veila_path_bool(
                    "veila-field-enabled",
                    concat!($base, ".enabled"),
                    true,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-width",
                    concat!($base, ".width"),
                    "318",
                    VeilaField::PathU16,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-color",
                    concat!($base, ".color"),
                    "rgba(...)",
                    VeilaField::PathText,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-font-family",
                    concat!($base, ".font_family"),
                    "Google Sans Flex",
                    VeilaField::PathText,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-font-size",
                    concat!($base, ".font_size"),
                    "16",
                    VeilaField::PathU16,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-font-weight",
                    concat!($base, ".font_weight"),
                    "400",
                    VeilaField::PathU16,
                    $json,
                ));
                items = items.push(self.veila_path_choice(
                    "veila-field-font-style",
                    concat!($base, ".font_style"),
                    VEILA_FONT_STYLES,
                    $json,
                ));
                position_rows!($json, $base);
            }};
        }
        macro_rules! power_button_group {
            ($json:expr, $base:literal, $heading:literal, $confirm_default:expr) => {{
                items = items.push(
                    text(self.tr($heading, &[]))
                        .size(15)
                        .font(theme::HEADING_FONT),
                );
                items = items.push(self.veila_path_bool(
                    "veila-field-enabled",
                    concat!($base, ".enabled"),
                    false,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-background-color",
                    concat!($base, ".background_color"),
                    "rgba(...)",
                    VeilaField::PathText,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-background-size",
                    concat!($base, ".background_size"),
                    "46",
                    VeilaField::PathU16,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-color",
                    concat!($base, ".color"),
                    "rgba(...)",
                    VeilaField::PathText,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-radius",
                    concat!($base, ".radius"),
                    "23",
                    VeilaField::PathU16,
                    $json,
                ));
                items = items.push(self.veila_path_input(
                    "veila-field-size",
                    concat!($base, ".size"),
                    "20",
                    VeilaField::PathU16,
                    $json,
                ));
                items = items.push(self.veila_path_bool(
                    "veila-field-confirm",
                    concat!($base, ".confirm"),
                    $confirm_default,
                    $json,
                ));
                position_rows!($json, $base);
            }};
        }

        items = items.push(
            text(self.tr("veila-background", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_choice(
            "veila-background-mode",
            "background.mode",
            VEILA_BACKGROUND_MODES,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-background-path",
                "background.path",
                "/path/to/wallpaper",
            ),
            (
                "veila-background-video-path",
                "background.video_path",
                "/path/to/video",
            ),
            ("veila-background-color", "background.color", "#rrggbb"),
            ("veila-background-tint", "background.tint", "rgba(...)"),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        items = items.push(self.veila_path_choice(
            "veila-background-scaling",
            "background.scaling",
            VEILA_BACKGROUND_SCALINGS,
            json,
        ));
        for (label, path) in [
            ("veila-background-blur-strength", "background.blur_strength"),
            ("veila-background-dim-strength", "background.dim_strength"),
        ] {
            items =
                items.push(self.veila_path_input(label, path, "0..255", VeilaField::PathU64, json));
        }

        items = items.push(
            text(self.tr("veila-background-outputs", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        for index in 0..json_array_len(json, "background.outputs") {
            items = items.push(
                column![
                    row![
                        self.veila_row_input(
                            "veila-field-name",
                            "background.outputs",
                            index,
                            "name",
                            "eDP-1",
                            VeilaField::RowText,
                            json,
                        ),
                        self.veila_row_delete(VeilaListKind::BackgroundOutputs, index),
                    ]
                    .spacing(8),
                    self.veila_row_input(
                        "veila-field-path",
                        "background.outputs",
                        index,
                        "path",
                        "/path/to/image",
                        VeilaField::RowText,
                        json,
                    ),
                ]
                .spacing(6),
            );
        }
        items = items.push(self.veila_list_add_button(
            "veila-background-outputs-add",
            VeilaListKind::BackgroundOutputs,
        ));

        items = items.push(
            text(self.tr("veila-background-slideshow", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-background-slideshow-enabled",
            "background.slideshow.enabled",
            true,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-background-slideshow-directory",
            "background.slideshow.directory",
            "/path/to/wallpapers",
            VeilaField::PathText,
            json,
        ));
        items = items.push(self.veila_path_choice(
            "veila-background-slideshow-order",
            "background.slideshow.order",
            VEILA_SLIDESHOW_ORDERS,
            json,
        ));
        items = items.push(self.veila_path_choice(
            "veila-background-slideshow-mode",
            "background.slideshow.mode",
            VEILA_SLIDESHOW_MODES,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-background-slideshow-change-every",
            "background.slideshow.change_every_seconds",
            "300",
            VeilaField::PathU64,
            json,
        ));
        items = items.push(
            text(self.tr("veila-background-slideshow-files", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        for index in 0..json_array_len(json, "background.slideshow.files") {
            items = items.push(
                row![
                    self.veila_row_input(
                        "veila-field-path",
                        "background.slideshow.files",
                        index,
                        "",
                        "/path/to/image",
                        VeilaField::RowText,
                        json,
                    ),
                    self.veila_row_delete(VeilaListKind::SlideshowFiles, index),
                ]
                .spacing(8),
            );
        }
        items = items.push(self.veila_list_add_button(
            "veila-background-slideshow-files-add",
            VeilaListKind::SlideshowFiles,
        ));

        items = items.push(
            text(self.tr("veila-background-gradient", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        for (label, path) in [
            (
                "veila-background-gradient-top-left",
                "background.gradient.top_left",
            ),
            (
                "veila-background-gradient-top-right",
                "background.gradient.top_right",
            ),
            (
                "veila-background-gradient-bottom-left",
                "background.gradient.bottom_left",
            ),
            (
                "veila-background-gradient-bottom-right",
                "background.gradient.bottom_right",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                "#rrggbb",
                VeilaField::PathText,
                json,
            ));
        }
        items = items.push(
            text(self.tr("veila-background-radial", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        for (label, path, placeholder) in [
            (
                "veila-background-radial-center",
                "background.radial.center",
                "#rrggbb",
            ),
            (
                "veila-background-radial-edge",
                "background.radial.edge",
                "#rrggbb",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        for (label, path) in [
            (
                "veila-background-radial-center-x",
                "background.radial.center_x",
            ),
            (
                "veila-background-radial-center-y",
                "background.radial.center_y",
            ),
            ("veila-background-radial-radius", "background.radial.radius"),
        ] {
            items = items.push(self.veila_path_input(label, path, "50", VeilaField::PathU64, json));
        }

        items = items.push(
            text(self.tr("veila-background-layered", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            text(self.tr("veila-background-layered-base", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_choice(
            "veila-background-layered-base-mode",
            "background.layered.base.mode",
            VEILA_LAYERED_BASE_MODES,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-background-layered-base-color",
            "background.layered.base.color",
            "#rrggbb",
            VeilaField::PathText,
            json,
        ));
        items = items.push(
            text(self.tr("veila-background-gradient", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        for (label, path) in [
            (
                "veila-background-gradient-top-left",
                "background.layered.base.gradient.top_left",
            ),
            (
                "veila-background-gradient-top-right",
                "background.layered.base.gradient.top_right",
            ),
            (
                "veila-background-gradient-bottom-left",
                "background.layered.base.gradient.bottom_left",
            ),
            (
                "veila-background-gradient-bottom-right",
                "background.layered.base.gradient.bottom_right",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                "#rrggbb",
                VeilaField::PathText,
                json,
            ));
        }
        items = items.push(
            text(self.tr("veila-background-radial", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        for (label, path, placeholder) in [
            (
                "veila-background-radial-center",
                "background.layered.base.radial.center",
                "#rrggbb",
            ),
            (
                "veila-background-radial-edge",
                "background.layered.base.radial.edge",
                "#rrggbb",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        for (label, path) in [
            (
                "veila-background-radial-center-x",
                "background.layered.base.radial.center_x",
            ),
            (
                "veila-background-radial-center-y",
                "background.layered.base.radial.center_y",
            ),
            (
                "veila-background-radial-radius",
                "background.layered.base.radial.radius",
            ),
        ] {
            items = items.push(self.veila_path_input(label, path, "50", VeilaField::PathU64, json));
        }
        items = items.push(
            text(self.tr("veila-background-layered-blobs", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        for index in 0..json_array_len(json, "background.layered.blobs") {
            items = items.push(
                column![
                    row![
                        self.veila_row_input(
                            "veila-field-color",
                            "background.layered.blobs",
                            index,
                            "color",
                            "#rrggbb",
                            VeilaField::RowText,
                            json,
                        ),
                        self.veila_row_delete(VeilaListKind::LayeredBlobs, index),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-opacity",
                            "background.layered.blobs",
                            index,
                            "opacity",
                            "18",
                            VeilaField::RowU8,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-x",
                            "background.layered.blobs",
                            index,
                            "x",
                            "50",
                            VeilaField::RowU8,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-y",
                            "background.layered.blobs",
                            index,
                            "y",
                            "50",
                            VeilaField::RowU8,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-size",
                            "background.layered.blobs",
                            index,
                            "size",
                            "36",
                            VeilaField::RowU8,
                            json,
                        ),
                    ]
                    .spacing(8),
                ]
                .spacing(6),
            );
        }
        items = items.push(self.veila_list_add_button(
            "veila-background-layered-blobs-add",
            VeilaListKind::LayeredBlobs,
        ));

        items = items.push(
            text(self.tr("veila-now-playing", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (heading, base, kind) in [
            (
                "veila-now-playing-include",
                "now_playing.include_players",
                VeilaListKind::NowPlayingInclude,
            ),
            (
                "veila-now-playing-exclude",
                "now_playing.exclude_players",
                VeilaListKind::NowPlayingExclude,
            ),
        ] {
            items = items.push(
                text(self.tr(heading, &[]))
                    .size(15)
                    .font(theme::HEADING_FONT),
            );
            for index in 0..json_array_len(json, base) {
                items = items.push(
                    row![
                        self.veila_row_input(
                            "veila-field-value",
                            base,
                            index,
                            "",
                            "spotify",
                            VeilaField::RowText,
                            json,
                        ),
                        self.veila_row_delete(kind, index),
                    ]
                    .spacing(8),
                );
            }
            let add_label = if matches!(kind, VeilaListKind::NowPlayingInclude) {
                "veila-now-playing-include-add"
            } else {
                "veila-now-playing-exclude-add"
            };
            items = items.push(self.veila_list_add_button(add_label, kind));
        }

        items = items.push(
            text(self.tr("veila-visuals", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );

        items = items.push(
            text(self.tr("veila-visuals-input", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        for (label, path, placeholder) in [
            (
                "veila-field-placeholder",
                "visuals.input.placeholder",
                "Password",
            ),
            (
                "veila-field-reveal-hint",
                "visuals.input.reveal_hint",
                "Press any key",
            ),
            (
                "veila-field-font-family",
                "visuals.input.font_family",
                "Google Sans Flex",
            ),
            (
                "veila-field-background-color",
                "visuals.input.background_color",
                "rgba(...)",
            ),
            (
                "veila-field-border-color",
                "visuals.input.border_color",
                "rgba(...)",
            ),
            (
                "veila-field-mask-color",
                "visuals.input.mask_color",
                "#ffffff",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        items = items.push(self.veila_path_bool(
            "veila-field-reveal-on-interaction",
            "visuals.input.reveal_on_interaction",
            false,
            json,
        ));
        items = items.push(self.veila_path_choice(
            "veila-field-reveal-mode",
            "visuals.input.reveal_mode",
            VEILA_INPUT_REVEAL_MODES,
            json,
        ));
        items = items.push(self.veila_path_choice(
            "veila-field-font-style",
            "visuals.input.font_style",
            VEILA_FONT_STYLES,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-font-weight",
                "visuals.input.font_weight",
                "400",
            ),
            ("veila-field-font-size", "visuals.input.font_size", "16"),
            ("veila-field-width", "visuals.input.width", "310"),
            ("veila-field-height", "visuals.input.height", "54"),
            ("veila-field-radius", "visuals.input.radius", "10"),
            (
                "veila-field-border-width",
                "visuals.input.border_width",
                "0",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathU16,
                json,
            ));
        }
        position_rows!(json, "visuals.input");

        items = items.push(
            text(self.tr("veila-visuals-avatar", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.avatar.enabled",
            true,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-image-path",
                "visuals.avatar.image_path",
                "/path/avatar.png",
            ),
            (
                "veila-field-background-color",
                "visuals.avatar.background_color",
                "rgba(...)",
            ),
            (
                "veila-field-ring-color",
                "visuals.avatar.ring_color",
                "rgba(...)",
            ),
            (
                "veila-field-icon-color",
                "visuals.avatar.icon_color",
                "rgba(...)",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        for (label, path, placeholder) in [
            ("veila-field-size", "visuals.avatar.size", "150"),
            ("veila-field-radius", "visuals.avatar.radius", "0"),
            (
                "veila-field-placeholder-padding",
                "visuals.avatar.placeholder_padding",
                "28",
            ),
            ("veila-field-ring-width", "visuals.avatar.ring_width", "0"),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathU16,
                json,
            ));
        }
        position_rows!(json, "visuals.avatar");

        items = items.push(
            text(self.tr("veila-visuals-username", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.username.enabled",
            true,
            json,
        ));
        for (label, path, placeholder) in [
            ("veila-field-text", "visuals.username.text", "username"),
            (
                "veila-field-font-family",
                "visuals.username.font_family",
                "Google Sans Flex",
            ),
            ("veila-field-color", "visuals.username.color", "rgba(...)"),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        items = items.push(self.veila_path_choice(
            "veila-field-font-style",
            "visuals.username.font_style",
            VEILA_FONT_STYLES,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-font-weight",
                "visuals.username.font_weight",
                "400",
            ),
            ("veila-field-font-size", "visuals.username.font_size", "28"),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathU16,
                json,
            ));
        }
        position_rows!(json, "visuals.username");

        items = items.push(
            text(self.tr("veila-visuals-clock", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.clock.enabled",
            true,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-font-family",
                "visuals.clock.font_family",
                "Geom",
            ),
            ("veila-field-color", "visuals.clock.color", "rgba(...)"),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        for (label, path, placeholder) in [
            (
                "veila-field-font-weight",
                "visuals.clock.font_weight",
                "600",
            ),
            ("veila-field-font-size", "visuals.clock.font_size", "88"),
            (
                "veila-field-meridiem-font-size",
                "visuals.clock.meridiem_font_size",
                "22",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathU16,
                json,
            ));
        }
        for (label, path, placeholder) in [
            ("veila-field-meridiem-x", "visuals.clock.meridiem_x", "6"),
            ("veila-field-meridiem-y", "visuals.clock.meridiem_y", "7"),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathI16,
                json,
            ));
        }
        for (label, path, options) in [
            (
                "veila-field-font-style",
                "visuals.clock.font_style",
                VEILA_FONT_STYLES,
            ),
            (
                "veila-field-style",
                "visuals.clock.style",
                VEILA_CLOCK_STYLES,
            ),
            (
                "veila-field-format",
                "visuals.clock.format",
                VEILA_CLOCK_FORMATS,
            ),
        ] {
            items = items.push(self.veila_path_choice(label, path, options, json));
        }
        position_rows!(json, "visuals.clock");

        items = items.push(
            text(self.tr("veila-visuals-date", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.date.enabled",
            true,
            json,
        ));
        items = items.push(self.veila_path_choice(
            "veila-field-format",
            "visuals.date.format",
            VEILA_DATE_FORMATS,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-font-family",
                "visuals.date.font_family",
                "Geom",
            ),
            ("veila-field-color", "visuals.date.color", "rgba(...)"),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        items = items.push(self.veila_path_choice(
            "veila-field-font-style",
            "visuals.date.font_style",
            VEILA_FONT_STYLES,
            json,
        ));
        for (label, path, placeholder) in [
            ("veila-field-font-weight", "visuals.date.font_weight", "600"),
            ("veila-field-font-size", "visuals.date.font_size", "18"),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathU16,
                json,
            ));
        }
        position_rows!(json, "visuals.date");

        items = items.push(
            text(self.tr("veila-visuals-placeholder", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.placeholder.enabled",
            true,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-field-color",
            "visuals.placeholder.color",
            "rgba(...)",
            VeilaField::PathText,
            json,
        ));

        items = items.push(
            text(self.tr("veila-visuals-reveal", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_choice(
            "veila-field-mode",
            "visuals.reveal.mode",
            VEILA_REVEAL_DISPLAY_MODES,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-text",
                "visuals.reveal.text",
                "Press any key or click to continue",
            ),
            ("veila-field-color", "visuals.reveal.color", "rgba(...)"),
            (
                "veila-field-font-family",
                "visuals.reveal.font_family",
                "Google Sans Flex",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        items = items.push(self.veila_path_choice(
            "veila-field-font-style",
            "visuals.reveal.font_style",
            VEILA_FONT_STYLES,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-font-weight",
                "visuals.reveal.font_weight",
                "400",
            ),
            ("veila-field-font-size", "visuals.reveal.font_size", "16"),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathU16,
                json,
            ));
        }

        items = items.push(
            text(self.tr("veila-visuals-status", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.status.enabled",
            true,
            json,
        ));
        items = items.push(self.veila_path_choice(
            "veila-field-mode",
            "visuals.status.mode",
            VEILA_STATUS_DISPLAY_MODES,
            json,
        ));
        for (label, path) in [
            ("veila-field-color", "visuals.status.color"),
            ("veila-field-pending-color", "visuals.status.pending_color"),
            (
                "veila-field-rejected-color",
                "visuals.status.rejected_color",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                "rgba(...)",
                VeilaField::PathText,
                json,
            ));
        }
        position_rows!(json, "visuals.status");

        for (heading, base, default) in [
            ("veila-visuals-eye", "visuals.eye", true),
            ("veila-visuals-caps-lock", "visuals.caps_lock", true),
        ] {
            items = items.push(
                text(self.tr(heading, &[]))
                    .size(16)
                    .font(theme::HEADING_FONT),
            );
            let enabled_path = if base == "visuals.eye" {
                "visuals.eye.enabled"
            } else {
                "visuals.caps_lock.enabled"
            };
            let color_path = if base == "visuals.eye" {
                "visuals.eye.color"
            } else {
                "visuals.caps_lock.color"
            };
            items = items.push(self.veila_path_bool(
                "veila-field-enabled",
                enabled_path,
                default,
                json,
            ));
            items = items.push(self.veila_path_input(
                "veila-field-color",
                color_path,
                "rgba(...)",
                VeilaField::PathText,
                json,
            ));
        }

        for (
            heading,
            base,
            background_size_path,
            background_color_path,
            radius_path,
            size_path,
            color_path,
        ) in [
            (
                "veila-visuals-keyboard",
                "visuals.keyboard",
                "visuals.keyboard.background_size",
                "visuals.keyboard.background_color",
                "visuals.keyboard.radius",
                "visuals.keyboard.size",
                "visuals.keyboard.color",
            ),
            (
                "veila-visuals-battery",
                "visuals.battery",
                "visuals.battery.background_size",
                "visuals.battery.background_color",
                "visuals.battery.radius",
                "visuals.battery.size",
                "visuals.battery.color",
            ),
        ] {
            items = items.push(
                text(self.tr(heading, &[]))
                    .size(16)
                    .font(theme::HEADING_FONT),
            );
            let enabled_path = if base == "visuals.keyboard" {
                "visuals.keyboard.enabled"
            } else {
                "visuals.battery.enabled"
            };
            items =
                items.push(self.veila_path_bool("veila-field-enabled", enabled_path, true, json));
            for (label, path, placeholder) in [
                (
                    "veila-field-background-color",
                    background_color_path,
                    "rgba(...)",
                ),
                ("veila-field-color", color_path, "rgba(...)"),
            ] {
                items = items.push(self.veila_path_input(
                    label,
                    path,
                    placeholder,
                    VeilaField::PathText,
                    json,
                ));
            }
            for (label, path, placeholder) in [
                ("veila-field-background-size", background_size_path, "46"),
                ("veila-field-radius", radius_path, "23"),
                ("veila-field-size", size_path, "16"),
            ] {
                items = items.push(self.veila_path_input(
                    label,
                    path,
                    placeholder,
                    VeilaField::PathU16,
                    json,
                ));
            }
            let position_base = if base == "visuals.keyboard" {
                "visuals.keyboard"
            } else {
                "visuals.battery"
            };
            if position_base == "visuals.keyboard" {
                position_rows!(json, "visuals.keyboard");
            } else {
                position_rows!(json, "visuals.battery");
            }
        }

        items = items.push(
            text(self.tr("veila-visuals-power-status", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.power_status.enabled",
            false,
            json,
        ));
        position_rows!(json, "visuals.power_status");

        items = items.push(
            text(self.tr("veila-visuals-power", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        power_button_group!(
            json,
            "visuals.power.suspend",
            "veila-visuals-power-suspend",
            false
        );
        power_button_group!(
            json,
            "visuals.power.reboot",
            "veila-visuals-power-reboot",
            true
        );
        power_button_group!(
            json,
            "visuals.power.poweroff",
            "veila-visuals-power-poweroff",
            true
        );

        items = items.push(
            text(self.tr("veila-visuals-grid", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.grid.enabled",
            false,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-field-cell-size",
            "visuals.grid.cell_size",
            "40",
            VeilaField::PathU16,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-field-color",
            "visuals.grid.color",
            "rgba(...)",
            VeilaField::PathText,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-field-major-every",
            "visuals.grid.major_every",
            "4",
            VeilaField::PathU8,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-field-major-color",
            "visuals.grid.major_color",
            "rgba(...)",
            VeilaField::PathText,
            json,
        ));

        items = items.push(
            text(self.tr("veila-visuals-weather", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            text(self.tr("veila-visuals-weather-icon", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.weather.icon.enabled",
            true,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-field-size",
            "visuals.weather.icon.size",
            "40",
            VeilaField::PathU16,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-field-opacity",
            "visuals.weather.icon.opacity",
            "80",
            VeilaField::PathU8,
            json,
        ));
        position_rows!(json, "visuals.weather.icon");

        items = items.push(
            text(self.tr("veila-visuals-weather-temperature", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.weather.temperature.enabled",
            true,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-font-family",
                "visuals.weather.temperature.font_family",
                "Geom",
            ),
            (
                "veila-field-color",
                "visuals.weather.temperature.color",
                "rgba(...)",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        items = items.push(self.veila_path_choice(
            "veila-field-font-style",
            "visuals.weather.temperature.font_style",
            VEILA_FONT_STYLES,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-font-size",
                "visuals.weather.temperature.font_size",
                "40",
            ),
            (
                "veila-field-font-weight",
                "visuals.weather.temperature.font_weight",
                "600",
            ),
            (
                "veila-field-letter-spacing",
                "visuals.weather.temperature.letter_spacing",
                "0",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathU16,
                json,
            ));
        }
        position_rows!(json, "visuals.weather.temperature");

        items = items.push(
            text(self.tr("veila-visuals-weather-location", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.weather.location.enabled",
            true,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-font-family",
                "visuals.weather.location.font_family",
                "Google Sans Flex",
            ),
            (
                "veila-field-color",
                "visuals.weather.location.color",
                "rgba(...)",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathText,
                json,
            ));
        }
        items = items.push(self.veila_path_choice(
            "veila-field-font-style",
            "visuals.weather.location.font_style",
            VEILA_FONT_STYLES,
            json,
        ));
        for (label, path, placeholder) in [
            (
                "veila-field-font-size",
                "visuals.weather.location.font_size",
                "22",
            ),
            (
                "veila-field-font-weight",
                "visuals.weather.location.font_weight",
                "400",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathU16,
                json,
            ));
        }
        position_rows!(json, "visuals.weather.location");

        items = items.push(
            text(self.tr("veila-visuals-backdrop", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        for index in 0..json_array_len(json, "visuals.backdrop") {
            const BACKDROP: &str = "visuals.backdrop";
            items = items.push(
                column![
                    row![
                        self.veila_row_input(
                            "veila-field-name",
                            BACKDROP,
                            index,
                            "name",
                            "card",
                            VeilaField::RowText,
                            json,
                        ),
                        self.veila_row_delete(VeilaListKind::VisualsBackdrop, index),
                    ]
                    .spacing(8),
                    self.veila_row_bool(
                        "veila-field-enabled",
                        BACKDROP,
                        index,
                        "enabled",
                        true,
                        json,
                    ),
                    self.veila_row_choice(
                        "veila-field-show-when",
                        BACKDROP,
                        index,
                        "show_when",
                        VEILA_BACKDROP_SHOW_WHEN,
                        json,
                    ),
                    self.veila_row_choice(
                        "veila-field-mode",
                        BACKDROP,
                        index,
                        "mode",
                        VEILA_BACKDROP_MODES,
                        json,
                    ),
                    row![
                        self.veila_row_input(
                            "veila-field-color",
                            BACKDROP,
                            index,
                            "color",
                            "rgba(...)",
                            VeilaField::RowText,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-border-color",
                            BACKDROP,
                            index,
                            "border_color",
                            "rgba(...)",
                            VeilaField::RowText,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-blur-strength",
                            BACKDROP,
                            index,
                            "blur_strength",
                            "12",
                            VeilaField::RowU8,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-radius",
                            BACKDROP,
                            index,
                            "radius",
                            "10",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-border-width",
                            BACKDROP,
                            index,
                            "border_width",
                            "0",
                            VeilaField::RowU16,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_bool(
                            "veila-field-full-width",
                            BACKDROP,
                            index,
                            "full_width",
                            false,
                            json,
                        ),
                        self.veila_row_bool(
                            "veila-field-full-height",
                            BACKDROP,
                            index,
                            "full_height",
                            false,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-inset-top",
                            BACKDROP,
                            index,
                            "inset_top",
                            "0",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-inset-bottom",
                            BACKDROP,
                            index,
                            "inset_bottom",
                            "0",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-inset-left",
                            BACKDROP,
                            index,
                            "inset_left",
                            "0",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-inset-right",
                            BACKDROP,
                            index,
                            "inset_right",
                            "0",
                            VeilaField::RowU16,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-width",
                            BACKDROP,
                            index,
                            "width",
                            "400",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-height",
                            BACKDROP,
                            index,
                            "height",
                            "60",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-rotate",
                            BACKDROP,
                            index,
                            "rotate",
                            "0",
                            VeilaField::RowI16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-z",
                            BACKDROP,
                            index,
                            "z",
                            "0",
                            VeilaField::RowI16,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_choice(
                            "veila-field-halign",
                            BACKDROP,
                            index,
                            "halign",
                            VEILA_HORIZONTAL_ALIGN,
                            json,
                        ),
                        self.veila_row_choice(
                            "veila-field-valign",
                            BACKDROP,
                            index,
                            "valign",
                            VEILA_VERTICAL_ALIGN,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-x",
                            BACKDROP,
                            index,
                            "x",
                            "0",
                            VeilaField::RowI16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-y",
                            BACKDROP,
                            index,
                            "y",
                            "0",
                            VeilaField::RowI16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-relative-to",
                            BACKDROP,
                            index,
                            "relative_to",
                            "input",
                            VeilaField::RowText,
                            json,
                        ),
                    ]
                    .spacing(8),
                ]
                .spacing(6),
            );
        }
        items =
            items.push(self.veila_list_add_button(
                "veila-visuals-backdrop-add",
                VeilaListKind::VisualsBackdrop,
            ));

        items = items.push(
            text(self.tr("veila-visuals-layer", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        for index in 0..json_array_len(json, "visuals.layer") {
            const LAYER: &str = "visuals.layer";
            items = items.push(
                column![
                    row![
                        self.veila_row_input(
                            "veila-field-name",
                            LAYER,
                            index,
                            "name",
                            "header",
                            VeilaField::RowText,
                            json,
                        ),
                        self.veila_row_delete(VeilaListKind::VisualsLayer, index),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_bool(
                            "veila-field-enabled",
                            LAYER,
                            index,
                            "enabled",
                            true,
                            json,
                        ),
                        self.veila_row_choice(
                            "veila-field-kind",
                            LAYER,
                            index,
                            "kind",
                            VEILA_LAYER_KINDS,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-text",
                            LAYER,
                            index,
                            "text",
                            "text",
                            VeilaField::RowText,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-font-family",
                            LAYER,
                            index,
                            "font_family",
                            "Rajdhani",
                            VeilaField::RowText,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-font-weight",
                            LAYER,
                            index,
                            "font_weight",
                            "400",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-font-size",
                            LAYER,
                            index,
                            "font_size",
                            "24",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_choice(
                            "veila-field-font-style",
                            LAYER,
                            index,
                            "font_style",
                            VEILA_FONT_STYLES,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-color",
                            LAYER,
                            index,
                            "color",
                            "rgba(...)",
                            VeilaField::RowText,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-background-color",
                            LAYER,
                            index,
                            "background_color",
                            "rgba(...)",
                            VeilaField::RowText,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-width",
                            LAYER,
                            index,
                            "width",
                            "100",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-height",
                            LAYER,
                            index,
                            "height",
                            "30",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-padding",
                            LAYER,
                            index,
                            "padding",
                            "0",
                            VeilaField::RowU16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-radius",
                            LAYER,
                            index,
                            "radius",
                            "0",
                            VeilaField::RowU16,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-z",
                            LAYER,
                            index,
                            "z",
                            "0",
                            VeilaField::RowI16,
                            json,
                        ),
                        self.veila_row_choice(
                            "veila-field-halign",
                            LAYER,
                            index,
                            "halign",
                            VEILA_HORIZONTAL_ALIGN,
                            json,
                        ),
                        self.veila_row_choice(
                            "veila-field-valign",
                            LAYER,
                            index,
                            "valign",
                            VEILA_VERTICAL_ALIGN,
                            json,
                        ),
                    ]
                    .spacing(8),
                    row![
                        self.veila_row_input(
                            "veila-field-x",
                            LAYER,
                            index,
                            "x",
                            "0",
                            VeilaField::RowI16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-y",
                            LAYER,
                            index,
                            "y",
                            "0",
                            VeilaField::RowI16,
                            json,
                        ),
                        self.veila_row_input(
                            "veila-field-relative-to",
                            LAYER,
                            index,
                            "relative_to",
                            "backdrop",
                            VeilaField::RowText,
                            json,
                        ),
                    ]
                    .spacing(8),
                ]
                .spacing(6),
            );
        }
        items = items.push(
            self.veila_list_add_button("veila-visuals-layer-add", VeilaListKind::VisualsLayer),
        );

        items = items.push(
            text(self.tr("veila-visuals-now-playing", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.now_playing.enabled",
            true,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-field-fade-duration",
            "visuals.now_playing.fade_duration_ms",
            "320",
            VeilaField::PathU16,
            json,
        ));
        items = items.push(
            text(self.tr("veila-visuals-now-playing-artwork", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_bool(
            "veila-field-enabled",
            "visuals.now_playing.artwork.enabled",
            true,
            json,
        ));
        for (label, path, placeholder) in [
            ("veila-field-size", "visuals.now_playing.artwork.size", "44"),
            (
                "veila-field-radius",
                "visuals.now_playing.artwork.radius",
                "8",
            ),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                placeholder,
                VeilaField::PathU16,
                json,
            ));
        }
        items = items.push(self.veila_path_input(
            "veila-field-opacity",
            "visuals.now_playing.artwork.opacity",
            "90",
            VeilaField::PathU8,
            json,
        ));
        position_rows!(json, "visuals.now_playing.artwork");
        now_playing_text_group!(
            json,
            "visuals.now_playing.artist",
            "veila-visuals-now-playing-artist"
        );
        now_playing_text_group!(
            json,
            "visuals.now_playing.title",
            "veila-visuals-now-playing-title"
        );

        items = items.push(
            text(self.tr("veila-visuals-outputs", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.veila_path_choice(
            "veila-field-ui-mode",
            "visuals.outputs.ui_mode",
            VEILA_OUTPUT_UI_MODES,
            json,
        ));
        items = items.push(self.veila_path_input(
            "veila-field-ui-output",
            "visuals.outputs.ui_output",
            "eDP-1",
            VeilaField::PathText,
            json,
        ));

        items = items.push(
            text(self.tr("veila-visuals-palette", &[]))
                .size(16)
                .font(theme::HEADING_FONT),
        );
        for (label, path) in [
            ("veila-field-foreground", "visuals.palette.foreground"),
            ("veila-field-muted", "visuals.palette.muted"),
            ("veila-field-pending", "visuals.palette.pending"),
            ("veila-field-rejected", "visuals.palette.rejected"),
        ] {
            items = items.push(self.veila_path_input(
                label,
                path,
                "rgba(...)",
                VeilaField::PathText,
                json,
            ));
        }
        items = items.push(self.view_editor_actions(Component::Veila, dirty));
        if let Some(state) = self.validation_for(Component::Veila)
            && !matches!(&state.result, Ok(report) if report.is_valid())
        {
            items = items.push(
                button(text(self.tr("validation-open", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::OpenValidation),
            );
        }
        items.into()
    }

    fn veila_text_field(
        &self,
        label: &str,
        value: impl AsRef<str>,
        field: VeilaField,
    ) -> Element<'_, Message> {
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), value.as_ref())
                .on_input(move |value| Message::VeilaText(field, value))
                .width(Fill),
        )
    }

    fn veila_choice_field(
        &self,
        label: &str,
        options: &[&str],
        value: Option<String>,
        field: VeilaField,
    ) -> Element<'_, Message> {
        let options: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
        self.responsive_field(
            self.tr(label, &[]),
            styled_pick_list(options, value, move |value| {
                Message::VeilaChoice(field, value)
            })
            .width(Fill),
        )
    }

    fn veila_path_input(
        &self,
        label: &str,
        path: &'static str,
        placeholder: &str,
        make: fn(&'static str) -> VeilaField,
        json: &JsonValue,
    ) -> Element<'_, Message> {
        let value = json_text(json, path);
        let field = make(path);
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(placeholder, &value)
                .on_input(move |value| Message::VeilaText(field, value))
                .width(Fill),
        )
    }

    fn veila_path_choice(
        &self,
        label: &str,
        path: &'static str,
        options: &[&str],
        json: &JsonValue,
    ) -> Element<'_, Message> {
        let options: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
        let value = json_choice(json, path);
        self.responsive_field(
            self.tr(label, &[]),
            styled_pick_list(options, value, move |value| {
                Message::VeilaChoice(VeilaField::PathChoice(path), value)
            })
            .width(Fill),
        )
    }

    fn veila_path_bool(
        &self,
        label: &str,
        path: &'static str,
        default: bool,
        json: &JsonValue,
    ) -> Element<'_, Message> {
        checkbox(json_bool(json, path, default))
            .label(self.tr(label, &[]))
            .on_toggle(move |value| Message::VeilaBool(VeilaField::PathBool(path), value))
            .into()
    }

    #[allow(clippy::too_many_arguments)]
    fn veila_row_input(
        &self,
        label: &str,
        base: &'static str,
        index: usize,
        field_name: &'static str,
        placeholder: &str,
        make: fn(&'static str, usize, &'static str) -> VeilaField,
        json: &JsonValue,
    ) -> Element<'_, Message> {
        let value = json_row_text(json, base, index, field_name);
        let field = make(base, index, field_name);
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(placeholder, &value)
                .on_input(move |value| Message::VeilaText(field, value))
                .width(Fill),
        )
    }

    fn veila_row_choice(
        &self,
        label: &str,
        base: &'static str,
        index: usize,
        field_name: &'static str,
        options: &[&str],
        json: &JsonValue,
    ) -> Element<'_, Message> {
        let options: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
        let value = json_row_choice(json, base, index, field_name);
        let field = VeilaField::RowChoice(base, index, field_name);
        self.responsive_field(
            self.tr(label, &[]),
            styled_pick_list(options, value, move |value| {
                Message::VeilaChoice(field, value)
            })
            .width(Fill),
        )
    }

    fn veila_row_bool(
        &self,
        label: &str,
        base: &'static str,
        index: usize,
        field_name: &'static str,
        default: bool,
        json: &JsonValue,
    ) -> Element<'_, Message> {
        checkbox(json_row_bool(json, base, index, field_name, default))
            .label(self.tr(label, &[]))
            .on_toggle(move |value| {
                Message::VeilaBool(VeilaField::RowBool(base, index, field_name), value)
            })
            .into()
    }

    fn veila_row_delete(&self, kind: VeilaListKind, index: usize) -> Element<'_, Message> {
        button(text(self.tr("delete", &[])))
            .style(theme::danger_button)
            .on_press(Message::VeilaListDelete(kind, index))
            .into()
    }

    fn veila_list_add_button(&self, label: &str, kind: VeilaListKind) -> Element<'_, Message> {
        button(text(self.tr(label, &[])))
            .style(theme::primary_button)
            .on_press(Message::VeilaListAdd(kind))
            .into()
    }

    fn view_regreet(&self) -> Element<'_, Message> {
        let Some(form) = &self.regreet_form else {
            return self.view_placeholder(
                Component::Regreet,
                self.tr("section-regreet-desc", &[]).as_str(),
                self.args.regreet_config.as_deref(),
            );
        };
        let values = &form.values;
        let background = values.background.as_ref();
        let gtk = values.gtk.as_ref();
        let appearance = values.appearance.as_ref();
        let commands = values.commands.as_ref();
        let clock = values
            .widget
            .as_ref()
            .and_then(|widget| widget.clock.as_ref());
        let dirty = self.is_dirty_for_view(Component::Regreet);
        let mut items = column![
            text(self.component_name(Component::Regreet))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("regreet-session", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);
        if let Some(error) = &form.error {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        if let Some(error) = self
            .editors
            .get(&Component::Regreet)
            .and_then(|editor| editor.read_error.as_deref())
        {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        items = items.push(
            checkbox(values.skip_selection.unwrap_or(false))
                .label(self.tr("regreet-skip-selection", &[]))
                .on_toggle(|value| Message::RegreetBool(RegreetField::SkipSelection, value)),
        );
        items = items.push(
            text(self.tr("regreet-background", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.regreet_text_field(
                "regreet-background-path",
                background
                    .and_then(|background| background.path.clone())
                    .unwrap_or_default(),
                RegreetField::BackgroundPath,
            ),
        );
        items = items.push(self.regreet_choice_field(
            "regreet-background-fit",
            &["Fill", "Contain", "Cover", "ScaleDown"],
            background.and_then(|background| background.fit.clone()),
            RegreetField::BackgroundFit,
        ));
        items = items.push(
            text(self.tr("regreet-gtk", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            checkbox(
                gtk.and_then(|gtk| gtk.application_prefer_dark_theme)
                    .unwrap_or(false),
            )
            .label(self.tr("regreet-gtk-dark", &[]))
            .on_toggle(|value| Message::RegreetBool(RegreetField::GtkDarkTheme, value)),
        );
        items = items.push(
            checkbox(gtk.and_then(|gtk| gtk.cursor_blink).unwrap_or(true))
                .label(self.tr("regreet-gtk-cursor-blink", &[]))
                .on_toggle(|value| Message::RegreetBool(RegreetField::GtkCursorBlink, value)),
        );
        for (label, value, field) in [
            (
                "regreet-gtk-theme",
                gtk.and_then(|gtk| gtk.theme_name.clone())
                    .unwrap_or_default(),
                RegreetField::GtkTheme,
            ),
            (
                "regreet-gtk-icon-theme",
                gtk.and_then(|gtk| gtk.icon_theme_name.clone())
                    .unwrap_or_default(),
                RegreetField::GtkIconTheme,
            ),
            (
                "regreet-gtk-cursor-theme",
                gtk.and_then(|gtk| gtk.cursor_theme_name.clone())
                    .unwrap_or_default(),
                RegreetField::GtkCursorTheme,
            ),
            (
                "regreet-gtk-font",
                gtk.and_then(|gtk| gtk.font_name.clone())
                    .unwrap_or_default(),
                RegreetField::GtkFont,
            ),
        ] {
            items = items.push(self.regreet_text_field(label, value, field));
        }
        items = items.push(
            text(self.tr("regreet-appearance", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.regreet_text_field(
                "regreet-greeting",
                appearance
                    .and_then(|appearance| appearance.greeting_msg.clone())
                    .unwrap_or_default(),
                RegreetField::Greeting,
            ),
        );
        items = items.push(
            text(self.tr("regreet-clock", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "regreet-clock-format",
                clock
                    .and_then(|clock| clock.format.clone())
                    .unwrap_or_default(),
                RegreetField::ClockFormat,
            ),
            (
                "regreet-clock-resolution",
                clock
                    .and_then(|clock| clock.resolution.clone())
                    .unwrap_or_default(),
                RegreetField::ClockResolution,
            ),
            (
                "regreet-clock-timezone",
                clock
                    .and_then(|clock| clock.timezone.clone())
                    .unwrap_or_default(),
                RegreetField::ClockTimezone,
            ),
            (
                "regreet-clock-label-width",
                clock
                    .and_then(|clock| clock.label_width)
                    .map(|width| width.to_string())
                    .unwrap_or_default(),
                RegreetField::ClockLabelWidth,
            ),
            (
                "regreet-clock-locale",
                clock
                    .and_then(|clock| clock.locale.clone())
                    .unwrap_or_default(),
                RegreetField::ClockLocale,
            ),
        ] {
            items = items.push(self.regreet_text_field(label, value, field));
        }
        items = items.push(self.regreet_choice_field(
            "regreet-clock-justification",
            &["left", "center", "right", "fill"],
            clock.and_then(|clock| clock.justification.clone()),
            RegreetField::ClockJustification,
        ));
        items = items.push(self.regreet_choice_field(
            "regreet-clock-valign",
            &["top", "bottom", "start", "end", "center", "fill"],
            clock.and_then(|clock| clock.valign.clone()),
            RegreetField::ClockValign,
        ));
        items = items.push(self.regreet_choice_field(
            "regreet-clock-halign",
            &["left", "right", "start", "end", "center", "fill"],
            clock.and_then(|clock| clock.halign.clone()),
            RegreetField::ClockHalign,
        ));
        items = items.push(
            text(self.tr("regreet-commands", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "regreet-command-reboot",
                commands
                    .and_then(|commands| commands.reboot.as_ref())
                    .map(|words| words.join(" "))
                    .unwrap_or_default(),
                RegreetField::Reboot,
            ),
            (
                "regreet-command-poweroff",
                commands
                    .and_then(|commands| commands.poweroff.as_ref())
                    .map(|words| words.join(" "))
                    .unwrap_or_default(),
                RegreetField::Poweroff,
            ),
            (
                "regreet-command-x11-prefix",
                commands
                    .and_then(|commands| commands.x11_prefix.as_ref())
                    .map(|words| words.join(" "))
                    .unwrap_or_default(),
                RegreetField::X11Prefix,
            ),
        ] {
            items = items.push(self.regreet_text_field(label, value, field));
        }
        items = items.push(
            text(self.tr("regreet-env", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (index, (key, value)) in form.env_rows.iter().enumerate() {
            items = items.push(self.regreet_env_row(index, key, value));
        }
        items = items.push(
            button(text(self.tr("regreet-env-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::RegreetEnvAdd),
        );
        items = items.push(self.view_editor_actions(Component::Regreet, dirty));
        if let Some(state) = self.validation_for(Component::Regreet)
            && !matches!(&state.result, Ok(report) if report.is_valid())
        {
            items = items.push(
                button(text(self.tr("validation-open", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::OpenValidation),
            );
        }
        items.into()
    }

    fn regreet_text_field(
        &self,
        label: &str,
        value: impl Into<String>,
        field: RegreetField,
    ) -> Element<'_, Message> {
        let value: String = self
            .regreet_form
            .as_ref()
            .and_then(|form| {
                form.raw
                    .get(&regreet_raw_key(field))
                    .map(|(_, value)| value.clone())
            })
            .unwrap_or_else(|| value.into());
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), &value)
                .on_input(move |value| Message::RegreetText(field, value))
                .width(Fill),
        )
    }

    fn regreet_choice_field(
        &self,
        label: &str,
        options: &[&str],
        value: Option<String>,
        field: RegreetField,
    ) -> Element<'_, Message> {
        let options: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
        self.responsive_field(
            self.tr(label, &[]),
            styled_pick_list(options, value, move |value| {
                Message::RegreetChoice(field, value)
            })
            .width(Fill),
        )
    }

    fn regreet_env_row(&self, index: usize, key: &str, value: &str) -> Element<'_, Message> {
        let key_input = styled_input("NAME", key)
            .on_input(move |value| Message::RegreetEnvKey(index, value))
            .width(Fill);
        let value_input = styled_input("value", value)
            .on_input(move |value| Message::RegreetEnvValue(index, value))
            .width(Fill);
        let delete = button(text(self.tr("delete", &[])))
            .style(theme::danger_button)
            .on_press(Message::RegreetEnvDelete(index));
        if self.layout_mode() == LayoutMode::Narrow {
            column![key_input, value_input, delete].spacing(6).into()
        } else {
            row![key_input, value_input, delete].spacing(8).into()
        }
    }

    fn view_log_notify(&self) -> Element<'_, Message> {
        let missing = self
            .editors
            .get(&Component::LogNotify)
            .is_none_or(|editor| editor.original.is_empty() && editor.draft.is_empty());
        if missing {
            let mut items = column![
                text(self.component_name(Component::LogNotify))
                    .size(30)
                    .font(theme::HEADING_FONT),
                text(self.tr("section-log-notify-desc", &[]))
                    .size(14)
                    .style(theme::muted_text_style),
                container(text(self.tr("log-notify-missing", &[])))
                    .padding([8, 12])
                    .width(Fill)
                    .style(theme::notice_banner),
            ]
            .spacing(10);
            if let Some(error) = self
                .editors
                .get(&Component::LogNotify)
                .and_then(|editor| editor.read_error.as_deref())
            {
                items = items.push(
                    container(text(self.tr("read-error", &[("error", error)])))
                        .padding([8, 12])
                        .width(Fill)
                        .style(theme::error_banner),
                );
            }
            items = items.push(
                button(text(self.tr("log-notify-copy-system", &[])))
                    .style(theme::primary_button)
                    .on_press(Message::LogNotifyCopySystem),
            );
            return items.into();
        }
        let Some(form) = &self.log_notify_form else {
            return self.view_placeholder(
                Component::LogNotify,
                self.tr("section-log-notify-desc", &[]).as_str(),
                self.args.log_notify_config.as_deref(),
            );
        };
        let values = &form.values;
        let general = values.general.as_ref();
        let dirty = self.is_dirty_for_view(Component::LogNotify);
        let mut items = column![
            text(self.component_name(Component::LogNotify))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("section-log-notify-desc", &[]))
                .size(14)
                .style(theme::muted_text_style),
        ]
        .spacing(10);
        if let Some(error) = &form.error {
            items = items.push(
                container(text(self.tr("read-error", &[("error", error)])))
                    .padding([8, 12])
                    .width(Fill)
                    .style(theme::error_banner),
            );
        }
        if let Some(error) = self
            .editors
            .get(&Component::LogNotify)
            .and_then(|editor| editor.read_error.as_deref())
        {
            items = items.push(
                container(text(self.tr("read-error", &[("error", error)])))
                    .padding([8, 12])
                    .width(Fill)
                    .style(theme::error_banner),
            );
        }
        if let Some(notice) = self
            .editors
            .get(&Component::LogNotify)
            .and_then(|editor| editor.notice.as_deref())
        {
            items = items.push(
                container(text(notice.to_owned()))
                    .padding([8, 12])
                    .width(Fill)
                    .style(theme::notice_banner),
            );
        }
        items = items.push(
            text(self.tr("log-notify-general", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.log_notify_text_field(
                "log-notify-line-cap",
                general
                    .and_then(|general| general.line_cap_bytes)
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                "8192",
                LogNotifyField::GeneralLineCap,
            ),
        );
        items = items.push(
            self.log_notify_text_field(
                "log-notify-dropped-log",
                general
                    .and_then(|general| general.dropped_log.as_deref())
                    .unwrap_or_default(),
                "$XDG_STATE_HOME/log-notify/dropped.log",
                LogNotifyField::GeneralDroppedLog,
            ),
        );
        items = items.push(
            self.log_notify_text_field(
                "log-notify-dropped-log-max-bytes",
                general
                    .and_then(|general| general.dropped_log_max_bytes)
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                "1048576",
                LogNotifyField::GeneralDroppedLogMaxBytes,
            ),
        );
        items = items.push(
            self.log_notify_text_field(
                "log-notify-dropped-log-backups",
                general
                    .and_then(|general| general.dropped_log_backups)
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                "3",
                LogNotifyField::GeneralDroppedLogBackups,
            ),
        );
        items = items.push(
            text(self.tr("log-notify-sources", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (index, source) in values.sources.iter().enumerate() {
            let urgency = match source.urgency.unwrap_or(LogNotifyUrgency::Normal) {
                LogNotifyUrgency::Low => "low",
                LogNotifyUrgency::Normal => "normal",
                LogNotifyUrgency::Critical => "critical",
            };
            let card = column![
                row![
                    text(self.tr(
                        "log-notify-source-number",
                        &[("number", &(index + 1).to_string())]
                    ))
                    .size(16)
                    .font(theme::HEADING_FONT),
                    button(text("↑"))
                        .style(theme::sidebar_button)
                        .on_press(Message::LogNotifySourceMove(index, -1)),
                    button(text("↓"))
                        .style(theme::sidebar_button)
                        .on_press(Message::LogNotifySourceMove(index, 1)),
                    button(text(self.tr("delete", &[])))
                        .style(theme::danger_button)
                        .on_press(Message::LogNotifySourceDelete(index)),
                ]
                .spacing(8),
                self.log_notify_text_field(
                    "log-notify-source-path",
                    source.path.as_deref().unwrap_or_default(),
                    "/var/log/app.log",
                    LogNotifyField::SourcePath(index),
                ),
                self.log_notify_text_field(
                    "log-notify-source-pattern",
                    source.pattern.as_deref().unwrap_or_default(),
                    "ERROR",
                    LogNotifyField::SourcePattern(index),
                ),
                self.log_notify_text_field(
                    "log-notify-source-summary",
                    source.summary.as_deref().unwrap_or_default(),
                    "error",
                    LogNotifyField::SourceSummary(index),
                ),
                self.log_notify_text_field(
                    "log-notify-source-body",
                    source.body.as_deref().unwrap_or_default(),
                    "{line}",
                    LogNotifyField::SourceBody(index),
                ),
                self.responsive_field(
                    self.tr("log-notify-source-urgency", &[]),
                    styled_pick_list(
                        vec!["low".to_owned(), "normal".to_owned(), "critical".to_owned()],
                        Some(urgency.to_owned()),
                        move |value| Message::LogNotifyUrgency(index, value),
                    )
                    .width(Fill),
                ),
                self.log_notify_text_field(
                    "log-notify-source-cooldown",
                    source
                        .cooldown_secs
                        .map(|value| value.to_string())
                        .unwrap_or_default(),
                    "0",
                    LogNotifyField::SourceCooldown(index),
                ),
                self.log_notify_text_field(
                    "log-notify-source-queue",
                    source
                        .queue_capacity
                        .map(|value| value.to_string())
                        .unwrap_or_default(),
                    "10",
                    LogNotifyField::SourceQueueCapacity(index),
                ),
                checkbox(source.enabled.unwrap_or(true))
                    .label(self.tr("log-notify-source-enabled", &[]))
                    .on_toggle(move |value| Message::LogNotifyEnabled(index, value)),
            ]
            .spacing(8);
            items = items.push(
                container(card)
                    .padding(12)
                    .width(Fill)
                    .style(theme::content_card),
            );
        }
        items = items.push(
            button(text(self.tr("log-notify-add-source", &[])))
                .style(theme::primary_button)
                .on_press(Message::LogNotifySourceAdd),
        );
        items = items.push(self.view_editor_actions(Component::LogNotify, dirty));
        if let Some(state) = self.validation_for(Component::LogNotify)
            && !matches!(&state.result, Ok(report) if report.is_valid())
        {
            items = items.push(
                button(text(self.tr("validation-open", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::OpenValidation),
            );
        }
        items.into()
    }

    fn log_notify_text_field(
        &self,
        label: &str,
        value: impl Into<String>,
        placeholder: &'static str,
        field: LogNotifyField,
    ) -> Element<'_, Message> {
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(placeholder, &value.into())
                .on_input(move |value| Message::LogNotifyText(field, value))
                .width(Fill),
        )
    }

    fn view_greetd(&self) -> Element<'_, Message> {
        let Some(form) = &self.greetd_form else {
            return self.view_placeholder(
                Component::Greetd,
                self.tr("section-greetd-desc", &[]).as_str(),
                self.args.greetd_config.as_deref(),
            );
        };
        let values = &form.values;
        let terminal = values.terminal.as_ref();
        let general = values.general.as_ref();
        let default_session = values.default_session.as_ref();
        let initial_session = values.initial_session.as_ref();
        let dirty = self.is_dirty_for_view(Component::Greetd);
        let mut items = column![
            text(self.component_name(Component::Greetd))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("greetd-terminal", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);
        if let Some(error) = &form.error {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        if let Some(error) = self
            .editors
            .get(&Component::Greetd)
            .and_then(|editor| editor.read_error.as_deref())
        {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        items = items.push(
            self.greetd_text_field(
                "greetd-vt",
                terminal
                    .and_then(|terminal| terminal.vt.as_ref())
                    .map(toml_value_text)
                    .unwrap_or_default(),
                GreetdField::TerminalVt,
            ),
        );
        items = items.push(
            checkbox(
                terminal
                    .and_then(|terminal| terminal.switch)
                    .unwrap_or(false),
            )
            .label(self.tr("greetd-switch", &[]))
            .on_toggle(|value| Message::GreetdBool(GreetdField::TerminalSwitch, value)),
        );
        items = items.push(
            text(self.tr("greetd-general", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            checkbox(
                general
                    .and_then(|general| general.source_profile)
                    .unwrap_or(true),
            )
            .label(self.tr("greetd-source-profile", &[]))
            .on_toggle(|value| Message::GreetdBool(GreetdField::GeneralSourceProfile, value)),
        );
        for (label, value, field) in [
            (
                "greetd-runfile",
                general
                    .and_then(|general| general.runfile.as_deref())
                    .unwrap_or_default(),
                GreetdField::GeneralRunfile,
            ),
            (
                "greetd-service",
                general
                    .and_then(|general| general.service.as_deref())
                    .unwrap_or_default(),
                GreetdField::GeneralService,
            ),
        ] {
            items = items.push(self.greetd_text_field(label, value, field));
        }
        items = items.push(
            text(self.tr("greetd-default-session", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "greetd-command",
                default_session
                    .and_then(|session| session.command.as_deref())
                    .unwrap_or_default(),
                GreetdField::DefaultCommand,
            ),
            (
                "greetd-user",
                default_session
                    .and_then(|session| session.user.as_deref())
                    .unwrap_or_default(),
                GreetdField::DefaultUser,
            ),
            (
                "greetd-session-service",
                default_session
                    .and_then(|session| session.service.as_deref())
                    .unwrap_or_default(),
                GreetdField::DefaultService,
            ),
        ] {
            items = items.push(self.greetd_text_field(label, value, field));
        }
        items = items.push(
            text(self.tr("greetd-initial-session", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "greetd-command",
                initial_session
                    .and_then(|session| session.command.as_deref())
                    .unwrap_or_default(),
                GreetdField::InitialCommand,
            ),
            (
                "greetd-user",
                initial_session
                    .and_then(|session| session.user.as_deref())
                    .unwrap_or_default(),
                GreetdField::InitialUser,
            ),
            (
                "greetd-session-service",
                initial_session
                    .and_then(|session| session.service.as_deref())
                    .unwrap_or_default(),
                GreetdField::InitialService,
            ),
        ] {
            items = items.push(self.greetd_text_field(label, value, field));
        }
        items = items.push(self.view_editor_actions(Component::Greetd, dirty));
        if let Some(state) = self.validation_for(Component::Greetd)
            && !matches!(&state.result, Ok(report) if report.is_valid())
        {
            items = items.push(
                button(text(self.tr("validation-open", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::OpenValidation),
            );
        }
        items.into()
    }

    fn greetd_text_field(
        &self,
        label: &str,
        value: impl Into<String>,
        field: GreetdField,
    ) -> Element<'_, Message> {
        let value: String = self
            .greetd_form
            .as_ref()
            .and_then(|form| {
                form.raw
                    .get(&greetd_raw_key(field))
                    .map(|(_, value)| value.clone())
            })
            .unwrap_or_else(|| value.into());
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), &value)
                .on_input(move |value| Message::GreetdText(field, value))
                .width(Fill),
        )
    }

    fn niri_rule_exclude_row<'a>(
        &'a self,
        rule_index: usize,
        exclude_index: usize,
        matched: &NiriRuleMatch,
        layer: bool,
    ) -> Element<'a, Message> {
        let mut items = column![].spacing(4);
        if layer {
            items = items.push(
                self.responsive_field(
                    self.tr("niri-layer-namespace", &[]),
                    styled_input(
                        NiriRuleMatchField::Namespace.placeholder(),
                        matched.namespace.as_deref().unwrap_or_default(),
                    )
                    .on_input(move |value| {
                        Message::NiriLayerRuleExcludeText(
                            rule_index,
                            exclude_index,
                            NiriRuleMatchField::Namespace,
                            value,
                        )
                    })
                    .width(Fill),
                ),
            );
            items = items.push(
                checkbox(matched.at_startup.unwrap_or(false))
                    .label(self.tr("niri-layer-at-startup", &[]))
                    .on_toggle(move |value| {
                        Message::NiriLayerRuleExcludeBool(
                            rule_index,
                            exclude_index,
                            NiriRuleMatchField::AtStartup,
                            value,
                        )
                    }),
            );
        } else {
            for (label, value, field) in [
                (
                    "niri-rule-app-id",
                    matched.app_id.clone().unwrap_or_default(),
                    NiriRuleMatchField::AppId,
                ),
                (
                    "niri-rule-title",
                    matched.title.clone().unwrap_or_default(),
                    NiriRuleMatchField::Title,
                ),
            ] {
                items = items.push(
                    self.responsive_field(
                        self.tr(label, &[]),
                        styled_input(field.placeholder(), &value)
                            .on_input(move |value| {
                                Message::NiriWindowRuleExcludeText(
                                    rule_index,
                                    exclude_index,
                                    field,
                                    value,
                                )
                            })
                            .width(Fill),
                    ),
                );
            }
            for (label, checked, field) in [
                (
                    "niri-rule-is-active",
                    matched.is_active.unwrap_or(false),
                    NiriRuleMatchField::IsActive,
                ),
                (
                    "niri-rule-is-focused",
                    matched.is_focused.unwrap_or(false),
                    NiriRuleMatchField::IsFocused,
                ),
                (
                    "niri-rule-is-active-column",
                    matched.is_active_in_column.unwrap_or(false),
                    NiriRuleMatchField::IsActiveInColumn,
                ),
                (
                    "niri-rule-is-floating",
                    matched.is_floating.unwrap_or(false),
                    NiriRuleMatchField::IsFloating,
                ),
                (
                    "niri-rule-cast-target",
                    matched.is_window_cast_target.unwrap_or(false),
                    NiriRuleMatchField::IsWindowCastTarget,
                ),
                (
                    "niri-rule-is-urgent",
                    matched.is_urgent.unwrap_or(false),
                    NiriRuleMatchField::IsUrgent,
                ),
                (
                    "niri-rule-at-startup",
                    matched.at_startup.unwrap_or(false),
                    NiriRuleMatchField::AtStartup,
                ),
            ] {
                items = items.push(checkbox(checked).label(self.tr(label, &[])).on_toggle(
                    move |value| {
                        Message::NiriWindowRuleExcludeBool(rule_index, exclude_index, field, value)
                    },
                ));
            }
        }
        items = items.push(
            button(text(self.tr("delete", &[])))
                .style(theme::danger_button)
                .on_press(if layer {
                    Message::NiriLayerRuleExcludeDelete(rule_index, exclude_index)
                } else {
                    Message::NiriWindowRuleExcludeDelete(rule_index, exclude_index)
                }),
        );
        items.into()
    }

    fn view_niri(&self) -> Element<'_, Message> {
        let Some(form) = &self.niri_form else {
            return self.view_placeholder(
                Component::Niri,
                self.tr("section-niri-desc", &[]).as_str(),
                self.args.niri_config.as_deref(),
            );
        };
        let values = &form.values;
        let dirty = self.is_dirty_for_view(Component::Niri);
        let mut items = column![
            text(self.component_name(Component::Niri))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("niri-layout", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);
        if let Some(error) = &form.error {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        if let Some(error) = self
            .editors
            .get(&Component::Niri)
            .and_then(|editor| editor.read_error.as_deref())
        {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        if let Some(path) = self.args.niri_config.as_deref() {
            items = items.push(text(
                self.tr("section-override", &[("path", &path.display().to_string())]),
            ));
        }
        if let Some(version) = &self.niri_version
            && !version.starts_with("25.11")
        {
            items = items.push(text(
                self.tr("niri-version-warning", &[("version", version)]),
            ));
        }
        items = items.push(text(self.tr("niri-theming-overwrite-notice", &[])));
        for (label, value, field) in [
            (
                "niri-gaps",
                number_text(values.layout_gaps),
                NiriField::LayoutGaps,
            ),
            (
                "niri-border-width",
                number_text(values.layout_border_width),
                NiriField::BorderWidth,
            ),
            (
                "niri-focus-ring-width",
                number_text(values.layout_focus_ring_width),
                NiriField::FocusRingWidth,
            ),
            (
                "niri-strut-left",
                number_text(values.layout_struts.left),
                NiriField::StrutLeft,
            ),
            (
                "niri-strut-right",
                number_text(values.layout_struts.right),
                NiriField::StrutRight,
            ),
            (
                "niri-strut-top",
                number_text(values.layout_struts.top),
                NiriField::StrutTop,
            ),
            (
                "niri-strut-bottom",
                number_text(values.layout_struts.bottom),
                NiriField::StrutBottom,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }

        items = items.push(
            text(self.tr("niri-animations", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            checkbox(values.animations_off.unwrap_or(false))
                .label(self.tr("niri-animations-off", &[]))
                .on_toggle(|value| Message::NiriBool(NiriField::AnimationsOff, value)),
        );
        items = items.push(
            checkbox(values.animations_on.unwrap_or(false))
                .label(self.tr("niri-animations-on", &[]))
                .on_toggle(|value| Message::NiriBool(NiriField::AnimationsOn, value)),
        );
        for (label, value, field) in [
            (
                "niri-animations-slowdown",
                number_text(values.animations_slowdown),
                NiriField::AnimationsSlowdown,
            ),
            (
                "niri-window-open-ms",
                number_text(values.animations_window_open_ms),
                NiriField::WindowOpenMs,
            ),
            (
                "niri-window-open-curve",
                values
                    .animations_window_open_curve
                    .clone()
                    .unwrap_or_default(),
                NiriField::WindowOpenCurve,
            ),
            (
                "niri-window-close-ms",
                number_text(values.animations_window_close_ms),
                NiriField::WindowCloseMs,
            ),
            (
                "niri-window-close-curve",
                values
                    .animations_window_close_curve
                    .clone()
                    .unwrap_or_default(),
                NiriField::WindowCloseCurve,
            ),
            (
                "niri-window-open-custom-shader",
                values
                    .animations_window_open_custom_shader
                    .clone()
                    .unwrap_or_default(),
                NiriField::WindowOpenCustomShader,
            ),
            (
                "niri-window-open-spring-damping",
                number_text(
                    values
                        .animations_window_open_spring
                        .as_ref()
                        .and_then(|spring| spring.damping_ratio),
                ),
                NiriField::WindowOpenSpringDampingRatio,
            ),
            (
                "niri-window-open-spring-stiffness",
                number_text(
                    values
                        .animations_window_open_spring
                        .as_ref()
                        .and_then(|spring| spring.stiffness),
                ),
                NiriField::WindowOpenSpringStiffness,
            ),
            (
                "niri-window-open-spring-epsilon",
                number_text(
                    values
                        .animations_window_open_spring
                        .as_ref()
                        .and_then(|spring| spring.epsilon),
                ),
                NiriField::WindowOpenSpringEpsilon,
            ),
            (
                "niri-window-close-custom-shader",
                values
                    .animations_window_close_custom_shader
                    .clone()
                    .unwrap_or_default(),
                NiriField::WindowCloseCustomShader,
            ),
            (
                "niri-window-close-spring-damping",
                number_text(
                    values
                        .animations_window_close_spring
                        .as_ref()
                        .and_then(|spring| spring.damping_ratio),
                ),
                NiriField::WindowCloseSpringDampingRatio,
            ),
            (
                "niri-window-close-spring-stiffness",
                number_text(
                    values
                        .animations_window_close_spring
                        .as_ref()
                        .and_then(|spring| spring.stiffness),
                ),
                NiriField::WindowCloseSpringStiffness,
            ),
            (
                "niri-window-close-spring-epsilon",
                number_text(
                    values
                        .animations_window_close_spring
                        .as_ref()
                        .and_then(|spring| spring.epsilon),
                ),
                NiriField::WindowCloseSpringEpsilon,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }
        for (label, kind) in [
            (
                "niri-window-open-clear-spring",
                NiriAnimationKind::WindowOpen,
            ),
            (
                "niri-window-close-clear-spring",
                NiriAnimationKind::WindowClose,
            ),
        ] {
            items = items
                .push(button(text(self.tr(label, &[]))).on_press(Message::NiriClearSpring(kind)));
        }
        for (label, checked, field) in [
            (
                "niri-window-open-off",
                values.animations_window_open_off.unwrap_or(false),
                NiriField::WindowOpenOff,
            ),
            (
                "niri-window-close-off",
                values.animations_window_close_off.unwrap_or(false),
                NiriField::WindowCloseOff,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::NiriBool(field, value)),
            );
        }

        items = items.push(
            text(self.tr("niri-input", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "niri-keyboard-layout",
                values.keyboard_layout.clone().unwrap_or_default(),
                NiriField::KeyboardLayout,
            ),
            (
                "niri-keyboard-repeat-delay",
                number_text(values.keyboard_repeat_delay),
                NiriField::KeyboardRepeatDelay,
            ),
            (
                "niri-keyboard-repeat-rate",
                number_text(values.keyboard_repeat_rate),
                NiriField::KeyboardRepeatRate,
            ),
            (
                "niri-keyboard-track-layout",
                values.keyboard_track_layout.clone().unwrap_or_default(),
                NiriField::KeyboardTrackLayout,
            ),
            (
                "niri-touchpad-accel-speed",
                number_text(values.touchpad_accel_speed),
                NiriField::TouchpadAccelSpeed,
            ),
            (
                "niri-touchpad-accel-profile",
                values.touchpad_accel_profile.clone().unwrap_or_default(),
                NiriField::TouchpadAccelProfile,
            ),
            (
                "niri-mouse-accel-speed",
                number_text(values.mouse_accel_speed),
                NiriField::MouseAccelSpeed,
            ),
            (
                "niri-mouse-accel-profile",
                values.mouse_accel_profile.clone().unwrap_or_default(),
                NiriField::MouseAccelProfile,
            ),
            (
                "niri-cursor-size",
                number_text(values.cursor_size),
                NiriField::CursorSize,
            ),
            (
                "niri-cursor-theme",
                values.cursor_theme.clone().unwrap_or_default(),
                NiriField::CursorTheme,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }
        for (label, checked, field) in [
            (
                "niri-keyboard-numlock",
                values.keyboard_numlock.unwrap_or(false),
                NiriField::KeyboardNumlock,
            ),
            (
                "niri-touchpad-tap",
                values.touchpad_tap.unwrap_or(false),
                NiriField::TouchpadTap,
            ),
            (
                "niri-touchpad-natural-scroll",
                values.touchpad_natural_scroll.unwrap_or(false),
                NiriField::TouchpadNaturalScroll,
            ),
            (
                "niri-touchpad-dwt",
                values.touchpad_dwt.unwrap_or(false),
                NiriField::TouchpadDwt,
            ),
            (
                "niri-mouse-natural-scroll",
                values.mouse_natural_scroll.unwrap_or(false),
                NiriField::MouseNaturalScroll,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::NiriBool(field, value)),
            );
        }

        items = items.push(
            text(self.tr("niri-gestures", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "niri-edge-view-width",
                number_text(values.gestures.dnd_edge_view_scroll.trigger_width),
                NiriField::EdgeViewWidth,
            ),
            (
                "niri-edge-view-height",
                number_text(values.gestures.dnd_edge_view_scroll.trigger_height),
                NiriField::EdgeViewHeight,
            ),
            (
                "niri-edge-view-delay",
                number_text(values.gestures.dnd_edge_view_scroll.delay_ms),
                NiriField::EdgeViewDelay,
            ),
            (
                "niri-edge-view-speed",
                number_text(values.gestures.dnd_edge_view_scroll.max_speed),
                NiriField::EdgeViewSpeed,
            ),
            (
                "niri-edge-workspace-width",
                number_text(values.gestures.dnd_edge_workspace_switch.trigger_width),
                NiriField::EdgeWorkspaceWidth,
            ),
            (
                "niri-edge-workspace-height",
                number_text(values.gestures.dnd_edge_workspace_switch.trigger_height),
                NiriField::EdgeWorkspaceHeight,
            ),
            (
                "niri-edge-workspace-delay",
                number_text(values.gestures.dnd_edge_workspace_switch.delay_ms),
                NiriField::EdgeWorkspaceDelay,
            ),
            (
                "niri-edge-workspace-speed",
                number_text(values.gestures.dnd_edge_workspace_switch.max_speed),
                NiriField::EdgeWorkspaceSpeed,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }
        for (label, checked, field) in [
            (
                "niri-hot-corner-top-left",
                corner_enabled(values, "top-left"),
                NiriField::HotCornerTopLeft,
            ),
            (
                "niri-hot-corner-top-right",
                corner_enabled(values, "top-right"),
                NiriField::HotCornerTopRight,
            ),
            (
                "niri-hot-corner-bottom-left",
                corner_enabled(values, "bottom-left"),
                NiriField::HotCornerBottomLeft,
            ),
            (
                "niri-hot-corner-bottom-right",
                corner_enabled(values, "bottom-right"),
                NiriField::HotCornerBottomRight,
            ),
            (
                "niri-hot-corners-off",
                values.gestures.hot_corners_off,
                NiriField::HotCornersOff,
            ),
            (
                "niri-hotkey-skip",
                values.hotkey_overlay_skip_at_startup.unwrap_or(false),
                NiriField::HotkeySkip,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::NiriBool(field, value)),
            );
        }
        items = items.push(
            text(self.tr("niri-misc", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.niri_text_field(
            "niri-screenshot-path",
            values.screenshot_path.clone().unwrap_or_default(),
            NiriField::ScreenshotPath,
        ));
        items = items.push(self.niri_text_field(
            "niri-overview-zoom",
            number_text(values.overview_zoom),
            NiriField::OverviewZoom,
        ));
        items = items.push(self.niri_text_field(
            "niri-overview-backdrop",
            values.overview_backdrop_color.clone().unwrap_or_default(),
            NiriField::OverviewBackdropColor,
        ));
        for (label, value, field) in [
            (
                "niri-overview-shadow-softness",
                number_text(
                    values
                        .overview_workspace_shadow
                        .as_ref()
                        .and_then(|shadow| shadow.softness),
                ),
                NiriField::OverviewShadowSoftness,
            ),
            (
                "niri-overview-shadow-spread",
                number_text(
                    values
                        .overview_workspace_shadow
                        .as_ref()
                        .and_then(|shadow| shadow.spread),
                ),
                NiriField::OverviewShadowSpread,
            ),
            (
                "niri-overview-shadow-color",
                values
                    .overview_workspace_shadow
                    .as_ref()
                    .and_then(|shadow| shadow.color.clone())
                    .unwrap_or_default(),
                NiriField::OverviewShadowColor,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }
        items = items.push(
            checkbox(
                values
                    .overview_workspace_shadow
                    .as_ref()
                    .and_then(|shadow| shadow.off)
                    .unwrap_or(false),
            )
            .label(self.tr("niri-overview-shadow-off", &[]))
            .on_toggle(|value| Message::NiriBool(NiriField::OverviewShadowOff, value)),
        );
        items = items.push(self.niri_text_field(
            "niri-xwayland-path",
            values.xwayland_satellite_path.clone().unwrap_or_default(),
            NiriField::XwaylandPath,
        ));
        items = items.push(self.niri_text_field(
            "niri-mod-key",
            values.input_mod_key.clone().unwrap_or_default(),
            NiriField::InputModKey,
        ));
        items = items.push(self.niri_text_field(
            "niri-mod-key-nested",
            values.input_mod_key_nested.clone().unwrap_or_default(),
            NiriField::InputModKeyNested,
        ));
        items = items.push(
            text(self.tr("niri-trackpoint", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "niri-trackpoint-accel-speed",
                number_text(values.input_trackpoint.accel_speed),
                NiriField::TrackpointAccelSpeed,
            ),
            (
                "niri-trackpoint-accel-profile",
                values
                    .input_trackpoint
                    .accel_profile
                    .clone()
                    .unwrap_or_default(),
                NiriField::TrackpointAccelProfile,
            ),
            (
                "niri-trackpoint-scroll-method",
                values
                    .input_trackpoint
                    .scroll_method
                    .clone()
                    .unwrap_or_default(),
                NiriField::TrackpointScrollMethod,
            ),
            (
                "niri-trackpoint-scroll-button",
                number_text(values.input_trackpoint.scroll_button),
                NiriField::TrackpointScrollButton,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }
        for (label, checked, field) in [
            (
                "niri-trackpoint-off",
                values.input_trackpoint.off.unwrap_or(false),
                NiriField::TrackpointOff,
            ),
            (
                "niri-trackpoint-natural-scroll",
                values.input_trackpoint.natural_scroll.unwrap_or(false),
                NiriField::TrackpointNaturalScroll,
            ),
            (
                "niri-trackpoint-scroll-button-lock",
                values.input_trackpoint.scroll_button_lock.unwrap_or(false),
                NiriField::TrackpointScrollButtonLock,
            ),
            (
                "niri-trackpoint-left-handed",
                values.input_trackpoint.left_handed.unwrap_or(false),
                NiriField::TrackpointLeftHanded,
            ),
            (
                "niri-trackpoint-middle-emulation",
                values.input_trackpoint.middle_emulation.unwrap_or(false),
                NiriField::TrackpointMiddleEmulation,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::NiriBool(field, value)),
            );
        }

        items = items.push(
            text(self.tr("niri-layout-style", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "niri-layout-border-active-color",
                values
                    .layout_border_active_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutBorderActiveColor,
            ),
            (
                "niri-layout-border-inactive-color",
                values
                    .layout_border_inactive_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutBorderInactiveColor,
            ),
            (
                "niri-layout-border-urgent-color",
                values
                    .layout_border_urgent_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutBorderUrgentColor,
            ),
            (
                "niri-layout-border-active-gradient",
                gradient_text(values.layout_border_active_gradient.as_ref()),
                NiriField::LayoutBorderActiveGradient,
            ),
            (
                "niri-layout-border-inactive-gradient",
                gradient_text(values.layout_border_inactive_gradient.as_ref()),
                NiriField::LayoutBorderInactiveGradient,
            ),
            (
                "niri-layout-border-urgent-gradient",
                gradient_text(values.layout_border_urgent_gradient.as_ref()),
                NiriField::LayoutBorderUrgentGradient,
            ),
            (
                "niri-layout-focus-ring-active-color",
                values
                    .layout_focus_ring_active_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutFocusRingActiveColor,
            ),
            (
                "niri-layout-focus-ring-inactive-color",
                values
                    .layout_focus_ring_inactive_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutFocusRingInactiveColor,
            ),
            (
                "niri-layout-focus-ring-urgent-color",
                values
                    .layout_focus_ring_urgent_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutFocusRingUrgentColor,
            ),
            (
                "niri-layout-focus-ring-active-gradient",
                gradient_text(values.layout_focus_ring_active_gradient.as_ref()),
                NiriField::LayoutFocusRingActiveGradient,
            ),
            (
                "niri-layout-focus-ring-inactive-gradient",
                gradient_text(values.layout_focus_ring_inactive_gradient.as_ref()),
                NiriField::LayoutFocusRingInactiveGradient,
            ),
            (
                "niri-layout-focus-ring-urgent-gradient",
                gradient_text(values.layout_focus_ring_urgent_gradient.as_ref()),
                NiriField::LayoutFocusRingUrgentGradient,
            ),
            (
                "niri-layout-shadow-offset-x",
                number_text(values.layout_shadow_offset_x),
                NiriField::LayoutShadowOffsetX,
            ),
            (
                "niri-layout-shadow-offset-y",
                number_text(values.layout_shadow_offset_y),
                NiriField::LayoutShadowOffsetY,
            ),
            (
                "niri-layout-shadow-softness",
                number_text(values.layout_shadow_softness),
                NiriField::LayoutShadowSoftness,
            ),
            (
                "niri-layout-shadow-spread",
                number_text(values.layout_shadow_spread),
                NiriField::LayoutShadowSpread,
            ),
            (
                "niri-layout-shadow-color",
                values.layout_shadow_color.clone().unwrap_or_default(),
                NiriField::LayoutShadowColor,
            ),
            (
                "niri-layout-shadow-inactive-color",
                values
                    .layout_shadow_inactive_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutShadowInactiveColor,
            ),
            (
                "niri-layout-tab-gap",
                number_text(values.layout_tab_indicator_gap),
                NiriField::LayoutTabIndicatorGap,
            ),
            (
                "niri-layout-tab-width",
                number_text(values.layout_tab_indicator_width),
                NiriField::LayoutTabIndicatorWidth,
            ),
            (
                "niri-layout-tab-length",
                number_text(values.layout_tab_indicator_length_total_proportion),
                NiriField::LayoutTabIndicatorLength,
            ),
            (
                "niri-layout-tab-position",
                values
                    .layout_tab_indicator_position
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutTabIndicatorPosition,
            ),
            (
                "niri-layout-tab-gaps-between",
                number_text(values.layout_tab_indicator_gaps_between_tabs),
                NiriField::LayoutTabIndicatorGapsBetween,
            ),
            (
                "niri-layout-tab-corner-radius",
                number_text(values.layout_tab_indicator_corner_radius),
                NiriField::LayoutTabIndicatorCornerRadius,
            ),
            (
                "niri-layout-tab-active-color",
                values
                    .layout_tab_indicator_active_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutTabIndicatorActiveColor,
            ),
            (
                "niri-layout-tab-inactive-color",
                values
                    .layout_tab_indicator_inactive_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutTabIndicatorInactiveColor,
            ),
            (
                "niri-layout-tab-urgent-color",
                values
                    .layout_tab_indicator_urgent_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutTabIndicatorUrgentColor,
            ),
            (
                "niri-layout-tab-active-gradient",
                gradient_text(values.layout_tab_indicator_active_gradient.as_ref()),
                NiriField::LayoutTabIndicatorActiveGradient,
            ),
            (
                "niri-layout-tab-inactive-gradient",
                gradient_text(values.layout_tab_indicator_inactive_gradient.as_ref()),
                NiriField::LayoutTabIndicatorInactiveGradient,
            ),
            (
                "niri-layout-tab-urgent-gradient",
                gradient_text(values.layout_tab_indicator_urgent_gradient.as_ref()),
                NiriField::LayoutTabIndicatorUrgentGradient,
            ),
            (
                "niri-layout-insert-hint-color",
                values.layout_insert_hint_color.clone().unwrap_or_default(),
                NiriField::LayoutInsertHintColor,
            ),
            (
                "niri-layout-insert-hint-gradient",
                gradient_text(values.layout_insert_hint_gradient.as_ref()),
                NiriField::LayoutInsertHintGradient,
            ),
            (
                "niri-layout-preset-column-widths",
                values
                    .layout_preset_column_widths
                    .as_ref()
                    .map(|items| items.join(", "))
                    .unwrap_or_default(),
                NiriField::LayoutPresetColumnWidths,
            ),
            (
                "niri-layout-default-column-width",
                rule_size_text(values.layout_default_column_width.as_ref()),
                NiriField::LayoutDefaultColumnWidth,
            ),
            (
                "niri-layout-preset-window-heights",
                values
                    .layout_preset_window_heights
                    .as_ref()
                    .map(|items| items.join(", "))
                    .unwrap_or_default(),
                NiriField::LayoutPresetWindowHeights,
            ),
            (
                "niri-layout-center-focused-column",
                values
                    .layout_center_focused_column
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutCenterFocusedColumn,
            ),
            (
                "niri-layout-default-column-display",
                values
                    .layout_default_column_display
                    .clone()
                    .unwrap_or_default(),
                NiriField::LayoutDefaultColumnDisplay,
            ),
            (
                "niri-layout-background-color",
                values.layout_background_color.clone().unwrap_or_default(),
                NiriField::LayoutBackgroundColor,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }
        for (label, checked, field) in [
            (
                "niri-layout-border-off",
                values.layout_border_off.unwrap_or(false),
                NiriField::LayoutBorderOff,
            ),
            (
                "niri-layout-border-on",
                values.layout_border_on.unwrap_or(false),
                NiriField::LayoutBorderOn,
            ),
            (
                "niri-layout-focus-ring-off",
                values.layout_focus_ring_off.unwrap_or(false),
                NiriField::LayoutFocusRingOff,
            ),
            (
                "niri-layout-focus-ring-on",
                values.layout_focus_ring_on.unwrap_or(false),
                NiriField::LayoutFocusRingOn,
            ),
            (
                "niri-layout-shadow-off",
                values.layout_shadow_off.unwrap_or(false),
                NiriField::LayoutShadowOff,
            ),
            (
                "niri-layout-shadow-on",
                values.layout_shadow_on.unwrap_or(false),
                NiriField::LayoutShadowOn,
            ),
            (
                "niri-layout-shadow-draw-behind",
                values.layout_shadow_draw_behind_window.unwrap_or(false),
                NiriField::LayoutShadowDrawBehind,
            ),
            (
                "niri-layout-tab-off",
                values.layout_tab_indicator_off.unwrap_or(false),
                NiriField::LayoutTabIndicatorOff,
            ),
            (
                "niri-layout-tab-on",
                values.layout_tab_indicator_on.unwrap_or(false),
                NiriField::LayoutTabIndicatorOn,
            ),
            (
                "niri-layout-tab-hide-single",
                values
                    .layout_tab_indicator_hide_when_single_tab
                    .unwrap_or(false),
                NiriField::LayoutTabIndicatorHideSingle,
            ),
            (
                "niri-layout-tab-place-within-column",
                values
                    .layout_tab_indicator_place_within_column
                    .unwrap_or(false),
                NiriField::LayoutTabIndicatorPlaceWithinColumn,
            ),
            (
                "niri-layout-insert-hint-off",
                values.layout_insert_hint_off.unwrap_or(false),
                NiriField::LayoutInsertHintOff,
            ),
            (
                "niri-layout-insert-hint-on",
                values.layout_insert_hint_on.unwrap_or(false),
                NiriField::LayoutInsertHintOn,
            ),
            (
                "niri-layout-always-center-single-column",
                values.layout_always_center_single_column.unwrap_or(false),
                NiriField::LayoutAlwaysCenterSingleColumn,
            ),
            (
                "niri-layout-empty-workspace-above-first",
                values.layout_empty_workspace_above_first.unwrap_or(false),
                NiriField::LayoutEmptyWorkspaceAboveFirst,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::NiriBool(field, value)),
            );
        }
        items = items.push(
            text(self.tr("niri-animations-extra", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (name, kind, animation) in [
            (
                "workspace-switch",
                NiriAnimationKind::WorkspaceSwitch,
                &values.animations_workspace_switch,
            ),
            (
                "horizontal-view-movement",
                NiriAnimationKind::HorizontalViewMovement,
                &values.animations_horizontal_view_movement,
            ),
            (
                "window-movement",
                NiriAnimationKind::WindowMovement,
                &values.animations_window_movement,
            ),
            (
                "window-resize",
                NiriAnimationKind::WindowResize,
                &values.animations_window_resize,
            ),
            (
                "config-notification-open-close",
                NiriAnimationKind::ConfigNotification,
                &values.animations_config_notification_open_close,
            ),
            (
                "exit-confirmation-open-close",
                NiriAnimationKind::ExitConfirmation,
                &values.animations_exit_confirmation_open_close,
            ),
            (
                "screenshot-ui-open",
                NiriAnimationKind::ScreenshotUi,
                &values.animations_screenshot_ui_open,
            ),
            (
                "overview-open-close",
                NiriAnimationKind::OverviewOpenClose,
                &values.animations_overview_open_close,
            ),
            (
                "recent-windows-close",
                NiriAnimationKind::RecentWindowsClose,
                &values.animations_recent_windows_close,
            ),
        ] {
            items = items.push(text(name).size(16).font(theme::HEADING_FONT));
            items = items.push(
                checkbox(animation.off.unwrap_or(false))
                    .label(self.tr("niri-animation-off", &[]))
                    .on_toggle(move |value| {
                        Message::NiriBool(
                            NiriField::Animation(kind, NiriAnimationField::Off),
                            value,
                        )
                    }),
            );
            for (label, value, field) in [
                (
                    "niri-animation-duration-ms",
                    number_text(animation.duration_ms),
                    NiriAnimationField::DurationMs,
                ),
                (
                    "niri-animation-curve",
                    animation.curve.clone().unwrap_or_default(),
                    NiriAnimationField::Curve,
                ),
                (
                    "niri-animation-damping-ratio",
                    number_text(
                        animation
                            .spring
                            .as_ref()
                            .and_then(|spring| spring.damping_ratio),
                    ),
                    NiriAnimationField::DampingRatio,
                ),
                (
                    "niri-animation-stiffness",
                    number_text(
                        animation
                            .spring
                            .as_ref()
                            .and_then(|spring| spring.stiffness),
                    ),
                    NiriAnimationField::Stiffness,
                ),
                (
                    "niri-animation-epsilon",
                    number_text(animation.spring.as_ref().and_then(|spring| spring.epsilon)),
                    NiriAnimationField::Epsilon,
                ),
            ] {
                items = items.push(self.niri_text_field(
                    label,
                    value,
                    NiriField::Animation(kind, field),
                ));
            }
            items = items.push(
                button(text(self.tr("niri-animation-clear-spring", &[])))
                    .on_press(Message::NiriClearSpring(kind)),
            );
            if kind == NiriAnimationKind::WindowResize {
                items = items.push(self.niri_text_field(
                    "niri-animation-custom-shader",
                    animation.custom_shader.clone().unwrap_or_default(),
                    NiriField::Animation(kind, NiriAnimationField::CustomShader),
                ));
            }
        }
        items = items.push(
            text(self.tr("niri-input-extra", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "niri-keyboard-xkb-rules",
                values.keyboard_xkb_rules.clone().unwrap_or_default(),
                NiriField::KeyboardXkbRules,
            ),
            (
                "niri-keyboard-xkb-model",
                values.keyboard_xkb_model.clone().unwrap_or_default(),
                NiriField::KeyboardXkbModel,
            ),
            (
                "niri-keyboard-xkb-variant",
                values.keyboard_xkb_variant.clone().unwrap_or_default(),
                NiriField::KeyboardXkbVariant,
            ),
            (
                "niri-keyboard-xkb-options",
                values.keyboard_xkb_options.clone().unwrap_or_default(),
                NiriField::KeyboardXkbOptions,
            ),
            (
                "niri-keyboard-xkb-file",
                values.keyboard_xkb_file.clone().unwrap_or_default(),
                NiriField::KeyboardXkbFile,
            ),
            (
                "niri-touchpad-click-method",
                values.touchpad_click_method.clone().unwrap_or_default(),
                NiriField::TouchpadClickMethod,
            ),
            (
                "niri-touchpad-scroll-method",
                values.touchpad_scroll_method.clone().unwrap_or_default(),
                NiriField::TouchpadScrollMethod,
            ),
            (
                "niri-touchpad-scroll-button",
                number_text(values.touchpad_scroll_button),
                NiriField::TouchpadScrollButton,
            ),
            (
                "niri-touchpad-tap-button-map",
                values.touchpad_tap_button_map.clone().unwrap_or_default(),
                NiriField::TouchpadTapButtonMap,
            ),
            (
                "niri-touchpad-scroll-factor",
                number_text(values.touchpad_scroll_factor),
                NiriField::TouchpadScrollFactor,
            ),
            (
                "niri-mouse-scroll-method",
                values.mouse_scroll_method.clone().unwrap_or_default(),
                NiriField::MouseScrollMethod,
            ),
            (
                "niri-mouse-scroll-button",
                number_text(values.mouse_scroll_button),
                NiriField::MouseScrollButton,
            ),
            (
                "niri-mouse-scroll-factor",
                number_text(values.mouse_scroll_factor),
                NiriField::MouseScrollFactor,
            ),
            (
                "niri-focus-follows-mouse-max-scroll",
                values
                    .input_focus_follows_mouse_max_scroll_amount
                    .clone()
                    .unwrap_or_default(),
                NiriField::FocusFollowsMouseMaxScroll,
            ),
            (
                "niri-warp-mouse-to-focus-mode",
                values
                    .input_warp_mouse_to_focus_mode
                    .clone()
                    .unwrap_or_default(),
                NiriField::WarpMouseToFocusMode,
            ),
            (
                "niri-cursor-hide-after-inactive-ms",
                number_text(values.cursor_hide_after_inactive_ms),
                NiriField::CursorHideAfterInactiveMs,
            ),
            (
                "niri-overview-shadow-offset-x",
                number_text(
                    values
                        .overview_workspace_shadow
                        .as_ref()
                        .and_then(|shadow| shadow.offset.as_ref())
                        .and_then(|offset| offset.x),
                ),
                NiriField::OverviewShadowOffsetX,
            ),
            (
                "niri-overview-shadow-offset-y",
                number_text(
                    values
                        .overview_workspace_shadow
                        .as_ref()
                        .and_then(|shadow| shadow.offset.as_ref())
                        .and_then(|offset| offset.y),
                ),
                NiriField::OverviewShadowOffsetY,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }
        for (label, checked, field) in [
            (
                "niri-touchpad-off",
                values.touchpad_off.unwrap_or(false),
                NiriField::TouchpadOff,
            ),
            (
                "niri-touchpad-drag",
                values.touchpad_drag.unwrap_or(false),
                NiriField::TouchpadDrag,
            ),
            (
                "niri-touchpad-drag-lock",
                values.touchpad_drag_lock.unwrap_or(false),
                NiriField::TouchpadDragLock,
            ),
            (
                "niri-touchpad-dwtp",
                values.touchpad_dwtp.unwrap_or(false),
                NiriField::TouchpadDwtp,
            ),
            (
                "niri-touchpad-scroll-button-lock",
                values.touchpad_scroll_button_lock.unwrap_or(false),
                NiriField::TouchpadScrollButtonLock,
            ),
            (
                "niri-touchpad-left-handed",
                values.touchpad_left_handed.unwrap_or(false),
                NiriField::TouchpadLeftHanded,
            ),
            (
                "niri-touchpad-disabled-on-external-mouse",
                values.touchpad_disabled_on_external_mouse.unwrap_or(false),
                NiriField::TouchpadDisabledOnExternalMouse,
            ),
            (
                "niri-touchpad-middle-emulation",
                values.touchpad_middle_emulation.unwrap_or(false),
                NiriField::TouchpadMiddleEmulation,
            ),
            (
                "niri-mouse-off",
                values.mouse_off.unwrap_or(false),
                NiriField::MouseOff,
            ),
            (
                "niri-mouse-scroll-button-lock",
                values.mouse_scroll_button_lock.unwrap_or(false),
                NiriField::MouseScrollButtonLock,
            ),
            (
                "niri-mouse-left-handed",
                values.mouse_left_handed.unwrap_or(false),
                NiriField::MouseLeftHanded,
            ),
            (
                "niri-mouse-middle-emulation",
                values.mouse_middle_emulation.unwrap_or(false),
                NiriField::MouseMiddleEmulation,
            ),
            (
                "niri-focus-follows-mouse",
                values.input_focus_follows_mouse.unwrap_or(false),
                NiriField::FocusFollowsMouse,
            ),
            (
                "niri-warp-mouse-to-focus",
                values.input_warp_mouse_to_focus.unwrap_or(false),
                NiriField::WarpMouseToFocus,
            ),
            (
                "niri-cursor-hide-when-typing",
                values.cursor_hide_when_typing.unwrap_or(false),
                NiriField::CursorHideWhenTyping,
            ),
            (
                "niri-hotkey-hide-not-bound",
                values.hotkey_overlay_hide_not_bound.unwrap_or(false),
                NiriField::HotkeyHideNotBound,
            ),
            (
                "niri-xwayland-on",
                values.xwayland_satellite_on.unwrap_or(false),
                NiriField::XwaylandOn,
            ),
            (
                "niri-overview-shadow-on",
                values
                    .overview_workspace_shadow
                    .as_ref()
                    .and_then(|shadow| shadow.on)
                    .unwrap_or(false),
                NiriField::OverviewShadowOn,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::NiriBool(field, value)),
            );
        }
        items = items.push(
            text(self.tr("niri-switch-events", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "niri-switch-lid-open",
                values
                    .switch_events
                    .lid_open
                    .as_ref()
                    .map(|command| command.join(" "))
                    .unwrap_or_default(),
                NiriField::SwitchLidOpen,
            ),
            (
                "niri-switch-lid-close",
                values
                    .switch_events
                    .lid_close
                    .as_ref()
                    .map(|command| command.join(" "))
                    .unwrap_or_default(),
                NiriField::SwitchLidClose,
            ),
            (
                "niri-switch-tablet-mode-on",
                values
                    .switch_events
                    .tablet_mode_on
                    .as_ref()
                    .map(|command| command.join(" "))
                    .unwrap_or_default(),
                NiriField::SwitchTabletModeOn,
            ),
            (
                "niri-switch-tablet-mode-off",
                values
                    .switch_events
                    .tablet_mode_off
                    .as_ref()
                    .map(|command| command.join(" "))
                    .unwrap_or_default(),
                NiriField::SwitchTabletModeOff,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }
        items = items.push(
            text(self.tr("niri-recent-windows", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "niri-recent-debounce-ms",
                number_text(values.recent_windows_debounce_ms),
                NiriField::RecentWindowsDebounceMs,
            ),
            (
                "niri-recent-open-delay-ms",
                number_text(values.recent_windows_open_delay_ms),
                NiriField::RecentWindowsOpenDelayMs,
            ),
            (
                "niri-recent-highlight-active-color",
                values
                    .recent_windows_highlight_active_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::RecentWindowsHighlightActiveColor,
            ),
            (
                "niri-recent-highlight-urgent-color",
                values
                    .recent_windows_highlight_urgent_color
                    .clone()
                    .unwrap_or_default(),
                NiriField::RecentWindowsHighlightUrgentColor,
            ),
            (
                "niri-recent-highlight-padding",
                number_text(values.recent_windows_highlight_padding),
                NiriField::RecentWindowsHighlightPadding,
            ),
            (
                "niri-recent-highlight-corner-radius",
                number_text(values.recent_windows_highlight_corner_radius),
                NiriField::RecentWindowsHighlightCornerRadius,
            ),
            (
                "niri-recent-previews-max-height",
                number_text(values.recent_windows_previews_max_height),
                NiriField::RecentWindowsPreviewsMaxHeight,
            ),
            (
                "niri-recent-previews-max-scale",
                number_text(values.recent_windows_previews_max_scale),
                NiriField::RecentWindowsPreviewsMaxScale,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }
        for (label, checked, field) in [
            (
                "niri-recent-off",
                values.recent_windows_off.unwrap_or(false),
                NiriField::RecentWindowsOff,
            ),
            (
                "niri-recent-on",
                values.recent_windows_on.unwrap_or(false),
                NiriField::RecentWindowsOn,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::NiriBool(field, value)),
            );
        }
        items = items.push(
            text(self.tr("niri-trackball", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "niri-trackball-accel-speed",
                number_text(values.input_trackball.accel_speed),
                NiriField::TrackballAccelSpeed,
            ),
            (
                "niri-trackball-accel-profile",
                values
                    .input_trackball
                    .accel_profile
                    .clone()
                    .unwrap_or_default(),
                NiriField::TrackballAccelProfile,
            ),
            (
                "niri-trackball-scroll-method",
                values
                    .input_trackball
                    .scroll_method
                    .clone()
                    .unwrap_or_default(),
                NiriField::TrackballScrollMethod,
            ),
            (
                "niri-trackball-scroll-button",
                number_text(values.input_trackball.scroll_button),
                NiriField::TrackballScrollButton,
            ),
        ] {
            items = items.push(self.niri_text_field(label, value, field));
        }
        for (label, checked, field) in [
            (
                "niri-trackball-off",
                values.input_trackball.off.unwrap_or(false),
                NiriField::TrackballOff,
            ),
            (
                "niri-trackball-natural-scroll",
                values.input_trackball.natural_scroll.unwrap_or(false),
                NiriField::TrackballNaturalScroll,
            ),
            (
                "niri-trackball-scroll-button-lock",
                values.input_trackball.scroll_button_lock.unwrap_or(false),
                NiriField::TrackballScrollButtonLock,
            ),
            (
                "niri-trackball-left-handed",
                values.input_trackball.left_handed.unwrap_or(false),
                NiriField::TrackballLeftHanded,
            ),
            (
                "niri-trackball-middle-emulation",
                values.input_trackball.middle_emulation.unwrap_or(false),
                NiriField::TrackballMiddleEmulation,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::NiriBool(field, value)),
            );
        }

        for (label, checked, field) in [
            (
                "niri-clipboard-disable-primary",
                values.clipboard_disable_primary.unwrap_or(false),
                NiriField::ClipboardDisablePrimary,
            ),
            (
                "niri-xwayland-off",
                values.xwayland_satellite_off.unwrap_or(false),
                NiriField::XwaylandOff,
            ),
            (
                "niri-disable-power-key",
                values.input_disable_power_key.unwrap_or(false),
                NiriField::InputDisablePowerKey,
            ),
            (
                "niri-workspace-back-and-forth",
                values.input_workspace_back_and_forth.unwrap_or(false),
                NiriField::InputWorkspaceBackAndForth,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::NiriBool(field, value)),
            );
        }

        items = items.push(
            text(self.tr("niri-tablet", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.niri_text_field(
                "niri-tablet-map-output",
                values
                    .input_tablet
                    .map_to_output
                    .clone()
                    .unwrap_or_default(),
                NiriField::TabletMapOutput,
            ),
        );
        items = items.push(
            self.niri_text_field(
                "niri-tablet-calibration",
                values
                    .input_tablet
                    .calibration_matrix
                    .as_ref()
                    .map(|matrix| {
                        matrix
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default(),
                NiriField::TabletCalibration,
            ),
        );
        for (label, checked, field) in [
            (
                "niri-tablet-off",
                values.input_tablet.off.unwrap_or(false),
                NiriField::TabletOff,
            ),
            (
                "niri-tablet-left-handed",
                values.input_tablet.left_handed.unwrap_or(false),
                NiriField::TabletLeftHanded,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::NiriBool(field, value)),
            );
        }
        items = items.push(
            text(self.tr("niri-touch", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(self.niri_text_field(
            "niri-touch-map-output",
            values.input_touch.map_to_output.clone().unwrap_or_default(),
            NiriField::TouchMapOutput,
        ));
        items = items.push(
            self.niri_text_field(
                "niri-touch-calibration",
                values
                    .input_touch
                    .calibration_matrix
                    .as_ref()
                    .map(|matrix| {
                        matrix
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default(),
                NiriField::TouchCalibration,
            ),
        );
        items = items.push(
            checkbox(values.input_touch.off.unwrap_or(false))
                .label(self.tr("niri-touch-off", &[]))
                .on_toggle(|value| Message::NiriBool(NiriField::TouchOff, value)),
        );
        items = items.push(
            text(self.tr("niri-workspaces", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (index, workspace) in values.workspaces.iter().enumerate() {
            for (label, value, field) in [
                (
                    "niri-workspace-name",
                    workspace.name.clone(),
                    NiriWorkspaceField::Name,
                ),
                (
                    "niri-workspace-output",
                    workspace.open_on_output.clone().unwrap_or_default(),
                    NiriWorkspaceField::OpenOnOutput,
                ),
            ] {
                items = items.push(
                    self.responsive_field(
                        self.tr(label, &[]),
                        styled_input(field.placeholder(), &value)
                            .on_input(move |value| Message::NiriWorkspaceText(index, field, value))
                            .width(Fill),
                    ),
                );
            }
            items = items.push(
                text(self.tr("niri-workspace-layout", &[]))
                    .size(15)
                    .font(theme::HEADING_FONT),
            );
            items = items.push(text(self.tr("niri-workspace-layout-hint", &[])));
            let raw = self
                .niri_form
                .as_ref()
                .map(|form| &form.raw_workspace_layouts);
            for control in self.niri_layout_part_controls(
                workspace.layout.as_ref(),
                true,
                raw,
                index,
                move |field, value| Message::NiriWorkspaceLayoutText(index, field, value),
                move |field, value| Message::NiriWorkspaceLayoutBool(index, field, value),
            ) {
                items = items.push(control);
            }
            items = items.push(
                button(text(self.tr("niri-layout-override-clear", &[])))
                    .on_press(Message::NiriWorkspaceLayoutClear(index)),
            );
            items = items.push(
                button(text(self.tr("delete", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::NiriWorkspaceDelete(index)),
            );
        }
        items = items.push(
            button(text(self.tr("niri-workspace-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::NiriWorkspaceAdd),
        );
        items = items.push(
            text(self.tr("niri-window-rules", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (index, rule) in values.window_rules.iter().enumerate() {
            for (label, value, field) in [
                (
                    "niri-rule-app-id",
                    rule.app_id.clone().unwrap_or_default(),
                    NiriWindowRuleField::AppId,
                ),
                (
                    "niri-rule-title",
                    rule.title.clone().unwrap_or_default(),
                    NiriWindowRuleField::Title,
                ),
                (
                    "niri-rule-output",
                    rule.open_on_output.clone().unwrap_or_default(),
                    NiriWindowRuleField::OpenOnOutput,
                ),
                (
                    "niri-rule-workspace",
                    rule.open_on_workspace.clone().unwrap_or_default(),
                    NiriWindowRuleField::OpenOnWorkspace,
                ),
                (
                    "niri-rule-min-width",
                    number_text(rule.min_width),
                    NiriWindowRuleField::MinWidth,
                ),
                (
                    "niri-rule-min-height",
                    number_text(rule.min_height),
                    NiriWindowRuleField::MinHeight,
                ),
                (
                    "niri-rule-max-width",
                    number_text(rule.max_width),
                    NiriWindowRuleField::MaxWidth,
                ),
                (
                    "niri-rule-max-height",
                    number_text(rule.max_height),
                    NiriWindowRuleField::MaxHeight,
                ),
                (
                    "niri-rule-border-width",
                    number_text(rule.border_width),
                    NiriWindowRuleField::BorderWidth,
                ),
                (
                    "niri-rule-border-active-color",
                    rule.border_active_color.clone().unwrap_or_default(),
                    NiriWindowRuleField::BorderActiveColor,
                ),
                (
                    "niri-rule-border-inactive-color",
                    rule.border_inactive_color.clone().unwrap_or_default(),
                    NiriWindowRuleField::BorderInactiveColor,
                ),
                (
                    "niri-rule-border-urgent-color",
                    rule.border_urgent_color.clone().unwrap_or_default(),
                    NiriWindowRuleField::BorderUrgentColor,
                ),
                (
                    "niri-rule-border-active-gradient",
                    gradient_text(rule.border_active_gradient.as_ref()),
                    NiriWindowRuleField::BorderActiveGradient,
                ),
                (
                    "niri-rule-border-inactive-gradient",
                    gradient_text(rule.border_inactive_gradient.as_ref()),
                    NiriWindowRuleField::BorderInactiveGradient,
                ),
                (
                    "niri-rule-border-urgent-gradient",
                    gradient_text(rule.border_urgent_gradient.as_ref()),
                    NiriWindowRuleField::BorderUrgentGradient,
                ),
                (
                    "niri-rule-focus-width",
                    number_text(rule.focus_ring_width),
                    NiriWindowRuleField::FocusRingWidth,
                ),
                (
                    "niri-rule-focus-active-color",
                    rule.focus_ring_active_color.clone().unwrap_or_default(),
                    NiriWindowRuleField::FocusRingActiveColor,
                ),
                (
                    "niri-rule-focus-inactive-color",
                    rule.focus_ring_inactive_color.clone().unwrap_or_default(),
                    NiriWindowRuleField::FocusRingInactiveColor,
                ),
                (
                    "niri-rule-focus-urgent-color",
                    rule.focus_ring_urgent_color.clone().unwrap_or_default(),
                    NiriWindowRuleField::FocusRingUrgentColor,
                ),
                (
                    "niri-rule-focus-active-gradient",
                    gradient_text(rule.focus_ring_active_gradient.as_ref()),
                    NiriWindowRuleField::FocusRingActiveGradient,
                ),
                (
                    "niri-rule-focus-inactive-gradient",
                    gradient_text(rule.focus_ring_inactive_gradient.as_ref()),
                    NiriWindowRuleField::FocusRingInactiveGradient,
                ),
                (
                    "niri-rule-focus-urgent-gradient",
                    gradient_text(rule.focus_ring_urgent_gradient.as_ref()),
                    NiriWindowRuleField::FocusRingUrgentGradient,
                ),
                (
                    "niri-rule-tab-active",
                    rule.tab_indicator
                        .as_ref()
                        .and_then(|tab| tab.active_color.clone())
                        .unwrap_or_default(),
                    NiriWindowRuleField::TabIndicatorActiveColor,
                ),
                (
                    "niri-rule-tab-inactive",
                    rule.tab_indicator
                        .as_ref()
                        .and_then(|tab| tab.inactive_color.clone())
                        .unwrap_or_default(),
                    NiriWindowRuleField::TabIndicatorInactiveColor,
                ),
                (
                    "niri-rule-tab-urgent",
                    rule.tab_indicator
                        .as_ref()
                        .and_then(|tab| tab.urgent_color.clone())
                        .unwrap_or_default(),
                    NiriWindowRuleField::TabIndicatorUrgentColor,
                ),
                (
                    "niri-rule-tab-active-gradient",
                    gradient_text(
                        rule.tab_indicator
                            .as_ref()
                            .and_then(|tab| tab.active_gradient.as_ref()),
                    ),
                    NiriWindowRuleField::TabIndicatorActiveGradient,
                ),
                (
                    "niri-rule-tab-inactive-gradient",
                    gradient_text(
                        rule.tab_indicator
                            .as_ref()
                            .and_then(|tab| tab.inactive_gradient.as_ref()),
                    ),
                    NiriWindowRuleField::TabIndicatorInactiveGradient,
                ),
                (
                    "niri-rule-tab-urgent-gradient",
                    gradient_text(
                        rule.tab_indicator
                            .as_ref()
                            .and_then(|tab| tab.urgent_gradient.as_ref()),
                    ),
                    NiriWindowRuleField::TabIndicatorUrgentGradient,
                ),
                (
                    "niri-rule-default-column",
                    rule_size_text(rule.default_column_width.as_ref()),
                    NiriWindowRuleField::DefaultColumnWidth,
                ),
                (
                    "niri-rule-default-window",
                    rule_size_text(rule.default_window_height.as_ref()),
                    NiriWindowRuleField::DefaultWindowHeight,
                ),
                (
                    "niri-rule-column-display",
                    rule.default_column_display.clone().unwrap_or_default(),
                    NiriWindowRuleField::DefaultColumnDisplay,
                ),
                (
                    "niri-rule-floating-x",
                    number_text(
                        rule.default_floating_position
                            .as_ref()
                            .and_then(|position| position.x),
                    ),
                    NiriWindowRuleField::FloatingX,
                ),
                (
                    "niri-rule-floating-y",
                    number_text(
                        rule.default_floating_position
                            .as_ref()
                            .and_then(|position| position.y),
                    ),
                    NiriWindowRuleField::FloatingY,
                ),
                (
                    "niri-rule-floating-relative",
                    rule.default_floating_position
                        .as_ref()
                        .and_then(|position| position.relative_to.clone())
                        .unwrap_or_default(),
                    NiriWindowRuleField::FloatingRelativeTo,
                ),
                (
                    "niri-rule-corner-radius",
                    number_text(rule.geometry_corner_radius),
                    NiriWindowRuleField::GeometryCornerRadius,
                ),
                (
                    "niri-rule-block-out",
                    rule.block_out_from.clone().unwrap_or_default(),
                    NiriWindowRuleField::BlockOutFrom,
                ),
                (
                    "niri-rule-scroll-factor",
                    number_text(rule.scroll_factor),
                    NiriWindowRuleField::ScrollFactor,
                ),
                (
                    "niri-rule-opacity",
                    number_text(rule.opacity),
                    NiriWindowRuleField::RuleOpacity,
                ),
                (
                    "niri-rule-shadow-offset-x",
                    number_text(
                        rule.shadow
                            .as_ref()
                            .and_then(|shadow| shadow.offset.as_ref())
                            .and_then(|offset| offset.x),
                    ),
                    NiriWindowRuleField::ShadowOffsetX,
                ),
                (
                    "niri-rule-shadow-offset-y",
                    number_text(
                        rule.shadow
                            .as_ref()
                            .and_then(|shadow| shadow.offset.as_ref())
                            .and_then(|offset| offset.y),
                    ),
                    NiriWindowRuleField::ShadowOffsetY,
                ),
                (
                    "niri-rule-shadow-softness",
                    number_text(rule.shadow.as_ref().and_then(|shadow| shadow.softness)),
                    NiriWindowRuleField::ShadowSoftness,
                ),
                (
                    "niri-rule-shadow-spread",
                    number_text(rule.shadow.as_ref().and_then(|shadow| shadow.spread)),
                    NiriWindowRuleField::ShadowSpread,
                ),
                (
                    "niri-rule-shadow-color",
                    rule.shadow
                        .as_ref()
                        .and_then(|shadow| shadow.color.clone())
                        .unwrap_or_default(),
                    NiriWindowRuleField::ShadowColor,
                ),
            ] {
                let value = self
                    .niri_form
                    .as_ref()
                    .and_then(|form| form.raw_window_rules.get(&(index, field)).cloned())
                    .unwrap_or(value);
                items = items.push(
                    self.responsive_field(
                        self.tr(label, &[]),
                        styled_input(field.placeholder(), &value)
                            .on_input(move |value| Message::NiriWindowRuleText(index, field, value))
                            .width(Fill),
                    ),
                );
            }
            items = items.push(
                checkbox(
                    rule.shadow
                        .as_ref()
                        .and_then(|shadow| shadow.off)
                        .unwrap_or(false),
                )
                .label(self.tr("niri-rule-shadow-off", &[]))
                .on_toggle(move |value| {
                    Message::NiriWindowRuleBool(index, NiriWindowRuleField::ShadowOff, value)
                }),
            );
            for (label, checked, field) in [
                (
                    "niri-rule-is-active",
                    rule.is_active.unwrap_or(false),
                    NiriWindowRuleField::IsActive,
                ),
                (
                    "niri-rule-is-focused",
                    rule.is_focused.unwrap_or(false),
                    NiriWindowRuleField::IsFocused,
                ),
                (
                    "niri-rule-is-active-column",
                    rule.is_active_in_column.unwrap_or(false),
                    NiriWindowRuleField::IsActiveInColumn,
                ),
                (
                    "niri-rule-is-floating",
                    rule.is_floating.unwrap_or(false),
                    NiriWindowRuleField::IsFloating,
                ),
                (
                    "niri-rule-cast-target",
                    rule.is_window_cast_target.unwrap_or(false),
                    NiriWindowRuleField::IsWindowCastTarget,
                ),
                (
                    "niri-rule-is-urgent",
                    rule.is_urgent.unwrap_or(false),
                    NiriWindowRuleField::IsUrgent,
                ),
                (
                    "niri-rule-at-startup",
                    rule.at_startup.unwrap_or(false),
                    NiriWindowRuleField::MatchAtStartup,
                ),
                (
                    "niri-rule-maximized",
                    rule.open_maximized.unwrap_or(false),
                    NiriWindowRuleField::OpenMaximized,
                ),
                (
                    "niri-rule-maximized-edges",
                    rule.open_maximized_to_edges.unwrap_or(false),
                    NiriWindowRuleField::OpenMaximizedToEdges,
                ),
                (
                    "niri-rule-fullscreen",
                    rule.open_fullscreen.unwrap_or(false),
                    NiriWindowRuleField::OpenFullscreen,
                ),
                (
                    "niri-rule-floating",
                    rule.open_floating.unwrap_or(false),
                    NiriWindowRuleField::OpenFloating,
                ),
                (
                    "niri-rule-focused",
                    rule.open_focused.unwrap_or(false),
                    NiriWindowRuleField::OpenFocused,
                ),
                (
                    "niri-rule-draw-border-bg",
                    rule.draw_border_with_background.unwrap_or(false),
                    NiriWindowRuleField::DrawBorderWithBackground,
                ),
                (
                    "niri-rule-clip-geometry",
                    rule.clip_to_geometry.unwrap_or(false),
                    NiriWindowRuleField::ClipToGeometry,
                ),
                (
                    "niri-rule-baba-float",
                    rule.baba_is_float.unwrap_or(false),
                    NiriWindowRuleField::BabaIsFloat,
                ),
                (
                    "niri-rule-vrr",
                    rule.variable_refresh_rate.unwrap_or(false),
                    NiriWindowRuleField::VariableRefreshRate,
                ),
                (
                    "niri-rule-tiled-state",
                    rule.tiled_state.unwrap_or(false),
                    NiriWindowRuleField::TiledState,
                ),
            ] {
                items = items.push(
                    checkbox(checked)
                        .label(self.tr(label, &[]))
                        .on_toggle(move |value| Message::NiriWindowRuleBool(index, field, value)),
                );
            }
            if !rule.excludes.is_empty() {
                items = items.push(
                    text(self.tr("niri-rule-excludes", &[]))
                        .size(15)
                        .font(theme::HEADING_FONT),
                );
            }
            for (exclude_index, matched) in rule.excludes.iter().enumerate() {
                items =
                    items.push(self.niri_rule_exclude_row(index, exclude_index, matched, false));
            }
            items = items.push(
                button(text(self.tr("niri-rule-exclude-add", &[])))
                    .style(theme::primary_button)
                    .on_press(Message::NiriWindowRuleExcludeAdd(index)),
            );
            items = items.push(
                button(text(self.tr("delete", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::NiriWindowRuleDelete(index)),
            );
        }
        items = items.push(
            button(text(self.tr("niri-window-rule-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::NiriWindowRuleAdd),
        );
        items = items.push(
            text(self.tr("niri-layer-rules", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (index, rule) in values.layer_rules.iter().enumerate() {
            for (label, value, field) in [
                (
                    "niri-layer-namespace",
                    rule.namespace.clone().unwrap_or_default(),
                    NiriLayerRuleField::Namespace,
                ),
                (
                    "niri-layer-opacity",
                    number_text(rule.opacity),
                    NiriLayerRuleField::Opacity,
                ),
                (
                    "niri-layer-block-out",
                    rule.block_out_from.clone().unwrap_or_default(),
                    NiriLayerRuleField::BlockOutFrom,
                ),
                (
                    "niri-layer-radius",
                    number_text(rule.geometry_corner_radius),
                    NiriLayerRuleField::Radius,
                ),
                (
                    "niri-layer-shadow-offset-x",
                    number_text(
                        rule.shadow
                            .as_ref()
                            .and_then(|shadow| shadow.offset.as_ref())
                            .and_then(|offset| offset.x),
                    ),
                    NiriLayerRuleField::ShadowOffsetX,
                ),
                (
                    "niri-layer-shadow-offset-y",
                    number_text(
                        rule.shadow
                            .as_ref()
                            .and_then(|shadow| shadow.offset.as_ref())
                            .and_then(|offset| offset.y),
                    ),
                    NiriLayerRuleField::ShadowOffsetY,
                ),
                (
                    "niri-layer-shadow-softness",
                    number_text(rule.shadow.as_ref().and_then(|shadow| shadow.softness)),
                    NiriLayerRuleField::ShadowSoftness,
                ),
                (
                    "niri-layer-shadow-spread",
                    number_text(rule.shadow.as_ref().and_then(|shadow| shadow.spread)),
                    NiriLayerRuleField::ShadowSpread,
                ),
                (
                    "niri-layer-shadow-color",
                    rule.shadow
                        .as_ref()
                        .and_then(|shadow| shadow.color.clone())
                        .unwrap_or_default(),
                    NiriLayerRuleField::ShadowColor,
                ),
            ] {
                let value = self
                    .niri_form
                    .as_ref()
                    .and_then(|form| form.raw_layer_rules.get(&(index, field)).cloned())
                    .unwrap_or(value);
                items = items.push(
                    self.responsive_field(
                        self.tr(label, &[]),
                        styled_input(field.placeholder(), &value)
                            .on_input(move |value| Message::NiriLayerRuleText(index, field, value))
                            .width(Fill),
                    ),
                );
            }
            for (label, checked, field) in [
                (
                    "niri-layer-place-backdrop",
                    rule.place_within_backdrop.unwrap_or(false),
                    NiriLayerRuleField::PlaceWithinBackdrop,
                ),
                (
                    "niri-layer-float",
                    rule.baba_is_float.unwrap_or(false),
                    NiriLayerRuleField::BabaIsFloat,
                ),
                (
                    "niri-layer-at-startup",
                    rule.at_startup.unwrap_or(false),
                    NiriLayerRuleField::AtStartup,
                ),
                (
                    "niri-layer-shadow-off",
                    rule.shadow
                        .as_ref()
                        .and_then(|shadow| shadow.off)
                        .unwrap_or(false),
                    NiriLayerRuleField::ShadowOff,
                ),
            ] {
                items = items.push(
                    checkbox(checked)
                        .label(self.tr(label, &[]))
                        .on_toggle(move |value| Message::NiriLayerRuleBool(index, field, value)),
                );
            }
            if !rule.excludes.is_empty() {
                items = items.push(
                    text(self.tr("niri-rule-excludes", &[]))
                        .size(15)
                        .font(theme::HEADING_FONT),
                );
            }
            for (exclude_index, matched) in rule.excludes.iter().enumerate() {
                items = items.push(self.niri_rule_exclude_row(index, exclude_index, matched, true));
            }
            items = items.push(
                button(text(self.tr("niri-rule-exclude-add", &[])))
                    .style(theme::primary_button)
                    .on_press(Message::NiriLayerRuleExcludeAdd(index)),
            );
            items = items.push(
                button(text(self.tr("delete", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::NiriLayerRuleDelete(index)),
            );
        }
        items = items.push(
            button(text(self.tr("niri-layer-rule-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::NiriLayerRuleAdd),
        );
        items = items.push(
            text(self.tr("niri-debug", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for key in [
            "dbus-interfaces-in-non-session-instances",
            "wait-for-frame-completion-before-queueing",
            "enable-overlay-planes",
            "disable-cursor-plane",
            "disable-direct-scanout",
            "keep-max-bpc-unchanged",
            "restrict-primary-scanout-to-matching-format",
            "force-pipewire-invalid-modifier",
            "emulate-zero-presentation-time",
            "disable-resize-throttling",
            "disable-transactions",
            "keep-laptop-panel-on-when-lid-is-closed",
            "disable-monitor-names",
            "strict-new-window-focus-policy",
            "honor-xdg-activation-with-invalid-serial",
            "deactivate-unfocused-windows",
            "skip-cursor-only-updates-during-vrr",
        ] {
            let label = key.to_owned();
            let flag = key.to_owned();
            items = items.push(
                checkbox(values.debug.get(key).unwrap_or(false))
                    .label(label)
                    .on_toggle(move |value| Message::NiriDebugFlag(flag.clone(), value)),
            );
        }
        for (label, value, key) in [
            (
                "niri-debug-preview-render",
                values.debug.preview_render.clone().unwrap_or_default(),
                "preview-render",
            ),
            (
                "niri-debug-render-device",
                values.debug.render_drm_device.clone().unwrap_or_default(),
                "render-drm-device",
            ),
            (
                "niri-debug-ignore-devices",
                values.debug.ignored_drm_devices.join(", "),
                "ignore-drm-device",
            ),
        ] {
            let key = key.to_owned();
            items = items.push(
                self.responsive_field(
                    self.tr(label, &[]),
                    styled_input("", &value)
                        .on_input(move |value| Message::NiriDebugText(key.clone(), value))
                        .width(Fill),
                ),
            );
        }
        items = items.push(
            button(text(self.tr("niri-outputs", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::OpenNiriOutputs),
        );
        items = items.push(
            button(text(self.tr("niri-lists", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::OpenNiriLists),
        );
        items = items.push(
            button(text(self.tr("niri-binds", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::OpenNiriBinds),
        );
        if let Some(state) = self.validation_for(Component::Niri)
            && !matches!(&state.result, Ok(report) if report.is_valid())
        {
            items = items.push(
                button(text(self.tr("validation-open", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::OpenValidation),
            );
        }
        items = items.push(self.view_editor_actions(Component::Niri, dirty));
        if let Some(state) = self.validation_for(Component::Niri) {
            items = items.push(text(self.validation_text(state)));
        }
        items.into()
    }

    fn niri_text_field(
        &self,
        label: &str,
        value: impl Into<String>,
        field: NiriField,
    ) -> Element<'_, Message> {
        let value: String = self
            .niri_form
            .as_ref()
            .and_then(|form| {
                form.raw_main
                    .get(&niri_raw_key(field))
                    .map(|(_, value)| value.clone())
            })
            .unwrap_or_else(|| value.into());
        if let Some(options) = field.options() {
            let options: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
            let selected = (!value.is_empty()).then_some(value);
            return self.responsive_field(
                self.tr(label, &[]),
                styled_pick_list(options, selected, move |value| {
                    Message::NiriText(field, value)
                })
                .width(Fill),
            );
        }
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), &value)
                .on_input(move |value| Message::NiriText(field, value))
                .width(Fill),
        )
    }

    fn view_ashell(&self) -> Element<'_, Message> {
        let Some(form) = &self.ashell_form else {
            return self.view_placeholder(
                Component::Ashell,
                self.tr("section-ashell-desc", &[]).as_str(),
                self.args.ashell_config.as_deref(),
            );
        };
        let values = &form.values;
        let dirty = self.is_dirty_for_view(Component::Ashell);
        let mut items = column![
            text(self.component_name(Component::Ashell))
                .size(30)
                .font(theme::HEADING_FONT),
            text(self.tr("ashell-general", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(10);

        if let Some(error) = &form.error {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        if let Some(error) = self
            .editors
            .get(&Component::Ashell)
            .and_then(|editor| editor.read_error.as_deref())
        {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        if let Some(path) = self.args.ashell_config.as_deref() {
            items = items.push(text(
                self.tr("section-override", &[("path", &path.display().to_string())]),
            ));
        }

        items = items.push(self.text_field(
            "ashell-language",
            values.language.as_deref().unwrap_or_default(),
            AshellField::Language,
        ));
        items = items.push(self.text_field(
            "ashell-region",
            values.region.as_deref().unwrap_or_default(),
            AshellField::Region,
        ));
        items = items.push(self.text_field(
            "ashell-position",
            values.position.as_deref().unwrap_or_default(),
            AshellField::Position,
        ));
        items = items.push(self.text_field(
            "ashell-layer",
            values.layer.as_deref().unwrap_or_default(),
            AshellField::Layer,
        ));
        let outputs = self
            .ashell_form
            .as_ref()
            .and_then(|form| {
                form.raw
                    .get(&ashell_raw_key(AshellField::Outputs))
                    .map(|(_, value)| value.clone())
            })
            .unwrap_or_else(|| {
                values
                    .outputs
                    .as_ref()
                    .map(|value| match value {
                        toml::Value::String(value) => format!("\"{value}\""),
                        value => toml::to_string(value).unwrap_or_default().trim().to_owned(),
                    })
                    .unwrap_or_default()
            });
        items = items.push(
            self.responsive_field(
                self.tr("ashell-outputs", &[]),
                styled_input("", &outputs)
                    .on_input(Message::AshellOutputs)
                    .width(Fill),
            ),
        );
        items = items.push(
            checkbox(values.enable_esc_key.unwrap_or(false))
                .label(self.tr("ashell-esc", &[]))
                .on_toggle(|value| Message::AshellBool(AshellField::EscKey, value)),
        );
        items = items.push(
            checkbox(
                values
                    .animations
                    .as_ref()
                    .and_then(|animations| animations.enabled)
                    .unwrap_or(false),
            )
            .label(self.tr("ashell-animations", &[]))
            .on_toggle(|value| Message::AshellBool(AshellField::AnimationsEnabled, value)),
        );

        items = items.push(
            text(self.tr("ashell-logging", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-level",
                values
                    .logging
                    .as_ref()
                    .and_then(|logging| logging.level.as_deref())
                    .unwrap_or_default(),
                AshellField::LoggingLevel,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-target",
                values
                    .logging
                    .as_ref()
                    .and_then(|logging| logging.target.as_deref())
                    .unwrap_or_default(),
                AshellField::LoggingTarget,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-directory",
                values
                    .logging
                    .as_ref()
                    .and_then(|logging| logging.directory.as_deref())
                    .unwrap_or_default(),
                AshellField::LoggingDirectory,
            ),
        );

        items = items.push(
            text(self.tr("ashell-osd", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            checkbox(
                values
                    .osd
                    .as_ref()
                    .and_then(|osd| osd.enabled)
                    .unwrap_or(false),
            )
            .label(self.tr("ashell-osd-enabled", &[]))
            .on_toggle(|value| Message::AshellBool(AshellField::OsdEnabled, value)),
        );
        items = items.push(
            self.text_field(
                "ashell-osd-timeout",
                values
                    .osd
                    .as_ref()
                    .and_then(|osd| osd.timeout)
                    .map(|timeout| timeout.to_string())
                    .unwrap_or_default(),
                AshellField::OsdTimeout,
            ),
        );
        items = items.push(
            checkbox(
                values
                    .osd
                    .as_ref()
                    .and_then(|osd| osd.show_volume_percentage)
                    .unwrap_or(false),
            )
            .label(self.tr("ashell-osd-volume", &[]))
            .on_toggle(|value| Message::AshellBool(AshellField::OsdVolumePercentage, value)),
        );
        items = items.push(
            checkbox(
                values
                    .osd
                    .as_ref()
                    .and_then(|osd| osd.show_brightness_percentage)
                    .unwrap_or(false),
            )
            .label(self.tr("ashell-osd-brightness", &[]))
            .on_toggle(|value| Message::AshellBool(AshellField::OsdBrightnessPercentage, value)),
        );

        items = items.push(
            text(self.tr("ashell-updates", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-updates-check",
                values
                    .updates
                    .as_ref()
                    .and_then(|updates| updates.check_cmd.as_deref())
                    .unwrap_or_default(),
                AshellField::UpdatesCheckCommand,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-updates-update",
                values
                    .updates
                    .as_ref()
                    .and_then(|updates| updates.update_cmd.as_deref())
                    .unwrap_or_default(),
                AshellField::UpdatesUpdateCommand,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-updates-interval",
                values
                    .updates
                    .as_ref()
                    .and_then(|updates| updates.interval)
                    .map(|interval| interval.to_string())
                    .unwrap_or_default(),
                AshellField::UpdatesInterval,
            ),
        );

        items = items.push(
            text(self.tr("ashell-workspaces", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-workspaces-visibility",
                values
                    .workspaces
                    .as_ref()
                    .and_then(|workspaces| workspaces.visibility_mode.as_deref())
                    .unwrap_or_default(),
                AshellField::WorkspacesVisibility,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-workspaces-indicator",
                values
                    .workspaces
                    .as_ref()
                    .and_then(|workspaces| workspaces.indicator_format.as_deref())
                    .unwrap_or_default(),
                AshellField::WorkspacesIndicator,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-workspaces-max",
                values
                    .workspaces
                    .as_ref()
                    .and_then(|workspaces| workspaces.max_workspaces)
                    .map(|max| max.to_string())
                    .unwrap_or_default(),
                AshellField::WorkspacesMax,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-workspaces-names",
                values
                    .workspaces
                    .as_ref()
                    .and_then(|workspaces| workspaces.workspace_names.as_ref())
                    .map(|names| names.join(", "))
                    .unwrap_or_default(),
                AshellField::WorkspacesNames,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-workspaces-invert",
                values
                    .workspaces
                    .as_ref()
                    .and_then(|workspaces| workspaces.invert_scroll_direction.as_deref())
                    .unwrap_or_default(),
                AshellField::WorkspacesInvertScroll,
            ),
        );
        items = items.push(
            checkbox(
                values
                    .workspaces
                    .as_ref()
                    .and_then(|workspaces| workspaces.group_by_monitor)
                    .unwrap_or(false),
            )
            .label(self.tr("ashell-workspaces-group", &[]))
            .on_toggle(|value| Message::AshellBool(AshellField::WorkspacesGroupByMonitor, value)),
        );
        items = items.push(
            checkbox(
                values
                    .workspaces
                    .as_ref()
                    .and_then(|workspaces| workspaces.enable_workspace_filling)
                    .unwrap_or(false),
            )
            .label(self.tr("ashell-workspaces-filling", &[]))
            .on_toggle(|value| Message::AshellBool(AshellField::WorkspacesFilling, value)),
        );
        items = items.push(
            checkbox(
                values
                    .workspaces
                    .as_ref()
                    .and_then(|workspaces| workspaces.disable_special_workspaces)
                    .unwrap_or(false),
            )
            .label(self.tr("ashell-workspaces-special", &[]))
            .on_toggle(|value| Message::AshellBool(AshellField::WorkspacesSpecial, value)),
        );
        items = items.push(
            checkbox(
                values
                    .workspaces
                    .as_ref()
                    .and_then(|workspaces| workspaces.enable_virtual_desktops)
                    .unwrap_or(false),
            )
            .label(self.tr("ashell-workspaces-virtual", &[]))
            .on_toggle(|value| Message::AshellBool(AshellField::WorkspacesVirtual, value)),
        );

        items = items.push(
            text(self.tr("ashell-window-title", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-window-title-mode",
                values
                    .window_title
                    .as_ref()
                    .and_then(|window_title| window_title.mode.as_deref())
                    .unwrap_or_default(),
                AshellField::WindowTitleMode,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-window-title-truncate",
                values
                    .window_title
                    .as_ref()
                    .and_then(|window_title| window_title.truncate_title_after_length)
                    .map(|length| length.to_string())
                    .unwrap_or_default(),
                AshellField::WindowTitleTruncate,
            ),
        );

        items = items.push(
            text(self.tr("ashell-keyboard", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-keyboard-labels",
                values
                    .keyboard_layout
                    .as_ref()
                    .and_then(|keyboard| keyboard.labels.as_ref())
                    .map(|labels| {
                        labels
                            .iter()
                            .map(|(name, label)| format!("{name}={label}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default(),
                AshellField::KeyboardLayoutLabels,
            ),
        );

        items = items.push(
            text(self.tr("ashell-system-info", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-system-indicators",
                toml_display(
                    values
                        .system_info
                        .as_ref()
                        .and_then(|info| info.indicators.as_ref()),
                ),
                AshellField::SystemIndicators,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-system-interval",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.interval)
                    .map(|interval| interval.to_string())
                    .unwrap_or_default(),
                AshellField::SystemInterval,
            ),
        );
        items = items.push(
            text(self.tr("ashell-system-cpu", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-threshold-warn",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.cpu.as_ref())
                    .and_then(|cpu| cpu.warn_threshold)
                    .map(|threshold| threshold.to_string())
                    .unwrap_or_default(),
                AshellField::SystemCpuWarn,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-threshold-alert",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.cpu.as_ref())
                    .and_then(|cpu| cpu.alert_threshold)
                    .map(|threshold| threshold.to_string())
                    .unwrap_or_default(),
                AshellField::SystemCpuAlert,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-format",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.cpu.as_ref())
                    .and_then(|cpu| cpu.format.as_deref())
                    .unwrap_or_default(),
                AshellField::SystemCpuFormat,
            ),
        );
        items = items.push(
            text(self.tr("ashell-system-memory", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-threshold-warn",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.memory.as_ref())
                    .and_then(|memory| memory.warn_threshold)
                    .map(|threshold| threshold.to_string())
                    .unwrap_or_default(),
                AshellField::SystemMemoryWarn,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-threshold-alert",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.memory.as_ref())
                    .and_then(|memory| memory.alert_threshold)
                    .map(|threshold| threshold.to_string())
                    .unwrap_or_default(),
                AshellField::SystemMemoryAlert,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-format",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.memory.as_ref())
                    .and_then(|memory| memory.format.as_deref())
                    .unwrap_or_default(),
                AshellField::SystemMemoryFormat,
            ),
        );
        items = items.push(
            text(self.tr("ashell-system-temperature", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-threshold-warn",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.temperature.as_ref())
                    .and_then(|temperature| temperature.warn_threshold)
                    .map(|threshold| threshold.to_string())
                    .unwrap_or_default(),
                AshellField::SystemTemperatureWarn,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-threshold-alert",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.temperature.as_ref())
                    .and_then(|temperature| temperature.alert_threshold)
                    .map(|threshold| threshold.to_string())
                    .unwrap_or_default(),
                AshellField::SystemTemperatureAlert,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-sensor",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.temperature.as_ref())
                    .and_then(|temperature| temperature.sensor.as_deref())
                    .unwrap_or_default(),
                AshellField::SystemTemperatureSensor,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-units",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.temperature.as_ref())
                    .and_then(|temperature| temperature.units.as_deref())
                    .unwrap_or_default(),
                AshellField::SystemTemperatureUnits,
            ),
        );
        items = items.push(
            text(self.tr("ashell-system-disk", &[]))
                .size(15)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-threshold-warn",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.disk.as_ref())
                    .and_then(|disk| disk.warn_threshold)
                    .map(|threshold| threshold.to_string())
                    .unwrap_or_default(),
                AshellField::SystemDiskWarn,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-threshold-alert",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.disk.as_ref())
                    .and_then(|disk| disk.alert_threshold)
                    .map(|threshold| threshold.to_string())
                    .unwrap_or_default(),
                AshellField::SystemDiskAlert,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-format",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.disk.as_ref())
                    .and_then(|disk| disk.format.as_deref())
                    .unwrap_or_default(),
                AshellField::SystemDiskFormat,
            ),
        );
        items = items.push(
            self.text_field(
                "ashell-mounts",
                values
                    .system_info
                    .as_ref()
                    .and_then(|info| info.disk.as_ref())
                    .and_then(|disk| disk.mounts.as_ref())
                    .map(|mounts| mounts.join(", "))
                    .unwrap_or_default(),
                AshellField::SystemDiskMounts,
            ),
        );

        items = items.push(
            text(self.tr("ashell-notifications", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            self.text_field(
                "ashell-notifications-format",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.format.as_deref())
                    .unwrap_or_default(),
                AshellField::NotificationsFormat,
            ),
        );
        for (label, checked, field) in [
            (
                "ashell-notifications-timestamps",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.show_timestamps)
                    .unwrap_or(false),
                AshellField::NotificationsShowTimestamps,
            ),
            (
                "ashell-notifications-bodies",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.show_bodies)
                    .unwrap_or(false),
                AshellField::NotificationsShowBodies,
            ),
            (
                "ashell-notifications-grouped",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.grouped)
                    .unwrap_or(false),
                AshellField::NotificationsGrouped,
            ),
            (
                "ashell-notifications-toast",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.toast)
                    .unwrap_or(false),
                AshellField::NotificationsToast,
            ),
            (
                "ashell-notifications-timeout-bar",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.toast_timeout_bar)
                    .unwrap_or(false),
                AshellField::NotificationsToastTimeoutBar,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::AshellBool(field, value)),
            );
        }
        items = items.push(
            self.text_field(
                "ashell-notifications-position",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.toast_position.as_deref())
                    .unwrap_or_default(),
                AshellField::NotificationsToastPosition,
            ),
        );
        for (label, value, field) in [
            (
                "ashell-notifications-timeout",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.toast_timeout)
                    .map(|timeout| timeout.to_string())
                    .unwrap_or_default(),
                AshellField::NotificationsToastTimeout,
            ),
            (
                "ashell-notifications-limit",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.toast_limit)
                    .map(|limit| limit.to_string())
                    .unwrap_or_default(),
                AshellField::NotificationsToastLimit,
            ),
            (
                "ashell-notifications-max-height",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.toast_max_height)
                    .map(|height| height.to_string())
                    .unwrap_or_default(),
                AshellField::NotificationsToastMaxHeight,
            ),
            (
                "ashell-notifications-history",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.history_limit)
                    .map(|limit| limit.to_string())
                    .unwrap_or_default(),
                AshellField::NotificationsHistoryLimit,
            ),
            (
                "ashell-notifications-blocklist",
                values
                    .notifications
                    .as_ref()
                    .and_then(|notifications| notifications.blocklist.as_ref())
                    .map(|blocklist| blocklist.join(", "))
                    .unwrap_or_default(),
                AshellField::NotificationsBlocklist,
            ),
        ] {
            items = items.push(self.text_field(label, value, field));
        }

        items = items.push(
            text(self.tr("ashell-tray", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "ashell-tray-blocklist",
                values
                    .tray
                    .as_ref()
                    .and_then(|tray| tray.blocklist.as_ref())
                    .map(|blocklist| blocklist.join(", "))
                    .unwrap_or_default(),
                AshellField::TrayBlocklist,
            ),
            (
                "ashell-tray-right-click",
                values
                    .tray
                    .as_ref()
                    .and_then(|tray| tray.right_click.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::TrayRightClick,
            ),
        ] {
            items = items.push(self.text_field(label, value, field));
        }

        items = items.push(
            text(self.tr("ashell-tempo", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "ashell-tempo-clock",
                values
                    .tempo
                    .as_ref()
                    .and_then(|tempo| tempo.clock_format.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::TempoClockFormat,
            ),
            (
                "ashell-tempo-formats",
                values
                    .tempo
                    .as_ref()
                    .and_then(|tempo| tempo.formats.as_ref())
                    .map(|formats| formats.join(", "))
                    .unwrap_or_default(),
                AshellField::TempoFormats,
            ),
            (
                "ashell-tempo-timezones",
                values
                    .tempo
                    .as_ref()
                    .and_then(|tempo| tempo.timezones.as_ref())
                    .map(|timezones| timezones.join(", "))
                    .unwrap_or_default(),
                AshellField::TempoTimezones,
            ),
            (
                "ashell-tempo-weather-location",
                toml_display(
                    values
                        .tempo
                        .as_ref()
                        .and_then(|tempo| tempo.weather_location.as_ref()),
                ),
                AshellField::TempoWeatherLocation,
            ),
            (
                "ashell-tempo-weather-indicator",
                values
                    .tempo
                    .as_ref()
                    .and_then(|tempo| tempo.weather_indicator.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::TempoWeatherIndicator,
            ),
            (
                "ashell-tempo-wind-unit",
                values
                    .tempo
                    .as_ref()
                    .and_then(|tempo| tempo.wind_speed_unit.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::TempoWindSpeedUnit,
            ),
        ] {
            items = items.push(self.text_field(label, value, field));
        }

        items = items.push(
            text(self.tr("ashell-media-player", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        items = items.push(
            checkbox(
                values
                    .media_player
                    .as_ref()
                    .and_then(|media| media.menu_visualizer)
                    .unwrap_or(false),
            )
            .label(self.tr("ashell-media-menu-visualizer", &[]))
            .on_toggle(|value| Message::AshellBool(AshellField::MediaMenuVisualizer, value)),
        );
        for (label, value, field) in [
            (
                "ashell-media-format",
                values
                    .media_player
                    .as_ref()
                    .and_then(|media| media.indicator_format.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::MediaIndicatorFormat,
            ),
            (
                "ashell-media-fields",
                values
                    .media_player
                    .as_ref()
                    .and_then(|media| media.indicator_fields.as_ref())
                    .map(|fields| fields.join(", "))
                    .unwrap_or_default(),
                AshellField::MediaIndicatorFields,
            ),
            (
                "ashell-media-max-length",
                values
                    .media_player
                    .as_ref()
                    .and_then(|media| media.max_text_length)
                    .map(|length| length.to_string())
                    .unwrap_or_default(),
                AshellField::MediaMaxTextLength,
            ),
            (
                "ashell-media-visualizer",
                values
                    .media_player
                    .as_ref()
                    .and_then(|media| media.indicator_visualizer.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::MediaVisualizer,
            ),
            (
                "ashell-media-framerate",
                values
                    .media_player
                    .as_ref()
                    .and_then(|media| media.visualizer_framerate)
                    .map(|framerate| framerate.to_string())
                    .unwrap_or_default(),
                AshellField::MediaFramerate,
            ),
            (
                "ashell-media-control-left",
                values
                    .media_player
                    .as_ref()
                    .and_then(|media| media.indicator_controls.as_ref())
                    .and_then(|controls| controls.left.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::MediaControlLeft,
            ),
            (
                "ashell-media-control-middle",
                values
                    .media_player
                    .as_ref()
                    .and_then(|media| media.indicator_controls.as_ref())
                    .and_then(|controls| controls.middle.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::MediaControlMiddle,
            ),
            (
                "ashell-media-control-right",
                values
                    .media_player
                    .as_ref()
                    .and_then(|media| media.indicator_controls.as_ref())
                    .and_then(|controls| controls.right.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::MediaControlRight,
            ),
            (
                "ashell-media-control-scroll",
                values
                    .media_player
                    .as_ref()
                    .and_then(|media| media.indicator_controls.as_ref())
                    .and_then(|controls| controls.scroll.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::MediaControlScroll,
            ),
        ] {
            items = items.push(self.text_field(label, value, field));
        }

        items = items.push(
            text(self.tr("ashell-settings", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "ashell-settings-lock-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.lock_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsLockCmd,
            ),
            (
                "ashell-settings-shutdown-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.shutdown_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsShutdownCmd,
            ),
            (
                "ashell-settings-suspend-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.suspend_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsSuspendCmd,
            ),
            (
                "ashell-settings-hibernate-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.hibernate_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsHibernateCmd,
            ),
            (
                "ashell-settings-reboot-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.reboot_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsRebootCmd,
            ),
            (
                "ashell-settings-logout-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.logout_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsLogoutCmd,
            ),
            (
                "ashell-settings-battery-format",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.battery_format.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsBatteryFormat,
            ),
            (
                "ashell-settings-peripheral-battery-format",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.peripheral_battery_format.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsPeripheralBatteryFormat,
            ),
            (
                "ashell-settings-audio-format",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.audio_indicator_format.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsAudioIndicatorFormat,
            ),
            (
                "ashell-settings-microphone-format",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.microphone_indicator_format.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsMicrophoneIndicatorFormat,
            ),
            (
                "ashell-settings-network-format",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.network_indicator_format.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsNetworkIndicatorFormat,
            ),
            (
                "ashell-settings-network-backend",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.network_backend.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsNetworkBackend,
            ),
            (
                "ashell-settings-bluetooth-format",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.bluetooth_indicator_format.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsBluetoothIndicatorFormat,
            ),
            (
                "ashell-settings-brightness-format",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.brightness_indicator_format.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsBrightnessIndicatorFormat,
            ),
            (
                "ashell-settings-audio-sinks-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.audio_sinks_more_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsAudioSinksMoreCmd,
            ),
            (
                "ashell-settings-audio-sources-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.audio_sources_more_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsAudioSourcesMoreCmd,
            ),
            (
                "ashell-settings-audio-sink-post-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.audio_sink_post_switch_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsAudioSinkPostSwitchCmd,
            ),
            (
                "ashell-settings-audio-source-post-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.audio_source_post_switch_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsAudioSourcePostSwitchCmd,
            ),
            (
                "ashell-settings-wifi-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.wifi_more_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsWifiMoreCmd,
            ),
            (
                "ashell-settings-vpn-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.vpn_more_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsVpnMoreCmd,
            ),
            (
                "ashell-settings-bluetooth-cmd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.bluetooth_more_cmd.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::SettingsBluetoothMoreCmd,
            ),
            (
                "ashell-settings-volume-step",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.volume_step)
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                AshellField::SettingsVolumeStep,
            ),
            (
                "ashell-settings-max-volume",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.max_volume)
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                AshellField::SettingsMaxVolume,
            ),
            (
                "ashell-settings-peripheral-indicators",
                toml_display(
                    values
                        .settings
                        .as_ref()
                        .and_then(|settings| settings.peripheral_indicators.as_ref()),
                ),
                AshellField::SettingsPeripheralIndicators,
            ),
            (
                "ashell-settings-indicators",
                toml_display(
                    values
                        .settings
                        .as_ref()
                        .and_then(|settings| settings.indicators.as_ref()),
                ),
                AshellField::SettingsIndicators,
            ),
        ] {
            items = items.push(self.text_field(label, value, field));
        }
        for (label, checked, field) in [
            (
                "ashell-settings-battery-hide-full",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.battery_hide_when_full)
                    .unwrap_or(false),
                AshellField::SettingsBatteryHideWhenFull,
            ),
            (
                "ashell-settings-peripheral-expanded",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.peripheral_expanded_by_default)
                    .unwrap_or(false),
                AshellField::SettingsPeripheralExpanded,
            ),
            (
                "ashell-settings-battery-health",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.battery_health)
                    .unwrap_or(false),
                AshellField::SettingsBatteryHealth,
            ),
            (
                "ashell-settings-remove-airplane",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.remove_airplane_btn)
                    .unwrap_or(false),
                AshellField::SettingsRemoveAirplane,
            ),
            (
                "ashell-settings-remove-idle",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.remove_idle_btn)
                    .unwrap_or(false),
                AshellField::SettingsRemoveIdle,
            ),
            (
                "ashell-settings-remove-dnd",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.remove_dnd_btn)
                    .unwrap_or(false),
                AshellField::SettingsRemoveDnd,
            ),
            (
                "ashell-settings-tooltips",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.enable_tooltips)
                    .unwrap_or(false),
                AshellField::SettingsEnableTooltips,
            ),
            (
                "ashell-settings-keyboard-backlight",
                values
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.keyboard_backlight_slider)
                    .unwrap_or(false),
                AshellField::SettingsKeyboardBacklight,
            ),
        ] {
            items = items.push(
                checkbox(checked)
                    .label(self.tr(label, &[]))
                    .on_toggle(move |value| Message::AshellBool(field, value)),
            );
        }

        items = items.push(
            text(self.tr("ashell-appearance", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        );
        for (label, value, field) in [
            (
                "ashell-appearance-font",
                values
                    .appearance
                    .as_ref()
                    .and_then(|appearance| appearance.font_name.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::AppearanceFontName,
            ),
            (
                "ashell-appearance-weight",
                values
                    .appearance
                    .as_ref()
                    .and_then(|appearance| appearance.font_weight.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::AppearanceFontWeight,
            ),
            (
                "ashell-appearance-scale",
                values
                    .appearance
                    .as_ref()
                    .and_then(|appearance| appearance.scale_factor)
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                AshellField::AppearanceScaleFactor,
            ),
            (
                "ashell-appearance-opacity",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.opacity.as_ref()),
                ),
                AshellField::AppearanceOpacity,
            ),
            (
                "ashell-appearance-background",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.background_color.as_ref()),
                ),
                AshellField::AppearanceBackgroundColor,
            ),
            (
                "ashell-appearance-primary",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.primary_color.as_ref()),
                ),
                AshellField::AppearancePrimaryColor,
            ),
            (
                "ashell-appearance-success",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.success_color.as_ref()),
                ),
                AshellField::AppearanceSuccessColor,
            ),
            (
                "ashell-appearance-warning",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.warning_color.as_ref()),
                ),
                AshellField::AppearanceWarningColor,
            ),
            (
                "ashell-appearance-danger",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.danger_color.as_ref()),
                ),
                AshellField::AppearanceDangerColor,
            ),
            (
                "ashell-appearance-text",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.text_color.as_ref()),
                ),
                AshellField::AppearanceTextColor,
            ),
            (
                "ashell-appearance-workspace-colors",
                toml_list_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.workspace_colors.as_ref()),
                ),
                AshellField::AppearanceWorkspaceColors,
            ),
            (
                "ashell-appearance-special-colors",
                toml_list_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.special_workspace_colors.as_ref()),
                ),
                AshellField::AppearanceSpecialWorkspaceColors,
            ),
            (
                "ashell-appearance-blur",
                values
                    .appearance
                    .as_ref()
                    .and_then(|appearance| appearance.blur.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::AppearanceBlur,
            ),
            (
                "ashell-appearance-modules",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.modules.as_ref()),
                ),
                AshellField::AppearanceModules,
            ),
            (
                "ashell-appearance-bar-surface",
                values
                    .appearance
                    .as_ref()
                    .and_then(|appearance| appearance.bar.as_ref())
                    .and_then(|bar| bar.surface.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::AppearanceBarSurface,
            ),
            (
                "ashell-appearance-bar-radius",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.bar.as_ref())
                        .and_then(|bar| bar.radius.as_ref()),
                ),
                AshellField::AppearanceBarRadius,
            ),
            (
                "ashell-appearance-bar-margin",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.bar.as_ref())
                        .and_then(|bar| bar.margin.as_ref()),
                ),
                AshellField::AppearanceBarMargin,
            ),
            (
                "ashell-appearance-bar-padding",
                toml_display(
                    values
                        .appearance
                        .as_ref()
                        .and_then(|appearance| appearance.bar.as_ref())
                        .and_then(|bar| bar.padding.as_ref()),
                ),
                AshellField::AppearanceBarPadding,
            ),
            (
                "ashell-appearance-border-width",
                values
                    .appearance
                    .as_ref()
                    .and_then(|appearance| appearance.bar.as_ref())
                    .and_then(|bar| bar.border.as_ref())
                    .and_then(|border| border.width)
                    .map(|width| width.to_string())
                    .unwrap_or_default(),
                AshellField::AppearanceBarBorderWidth,
            ),
            (
                "ashell-appearance-border-color",
                values
                    .appearance
                    .as_ref()
                    .and_then(|appearance| appearance.bar.as_ref())
                    .and_then(|bar| bar.border.as_ref())
                    .and_then(|border| border.color.as_deref())
                    .unwrap_or_default()
                    .to_owned(),
                AshellField::AppearanceBarBorderColor,
            ),
            (
                "ashell-appearance-menu-backdrop",
                values
                    .appearance
                    .as_ref()
                    .and_then(|appearance| appearance.menu.as_ref())
                    .and_then(|menu| menu.backdrop)
                    .map(|backdrop| backdrop.to_string())
                    .unwrap_or_default(),
                AshellField::AppearanceMenuBackdrop,
            ),
        ] {
            items = items.push(self.text_field(label, value, field));
        }

        items = items.push(text(self.tr("ashell-more", &[])).size(12));
        if let Some(state) = self.validation_for(Component::Ashell)
            && !matches!(&state.result, Ok(report) if report.is_valid())
        {
            items = items.push(
                button(text(self.tr("validation-open", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::OpenValidation),
            );
        }
        items = items.push(self.view_editor_actions(Component::Ashell, dirty));
        items = items.push(
            button(text(self.tr("module-layout", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::OpenModuleLayout),
        );
        items = items.push(
            button(text(self.tr("custom-modules", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::OpenCustomModules),
        );
        items = items.push(
            button(text(self.tr("settings-buttons", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::OpenAshellButtons),
        );
        if let Some(state) = self.validation_for(Component::Ashell) {
            items = items.push(text(self.validation_text(state)));
        }
        items.into()
    }

    fn text_field(
        &self,
        label: &str,
        value: impl Into<String>,
        field: AshellField,
    ) -> Element<'_, Message> {
        let value: String = self
            .ashell_form
            .as_ref()
            .and_then(|form| {
                form.raw
                    .get(&ashell_raw_key(field))
                    .map(|(_, value)| value.clone())
            })
            .unwrap_or_else(|| value.into());
        if let Some(options) = field.options() {
            let options: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
            let selected = (!value.is_empty()).then_some(value);
            return self.responsive_field(
                self.tr(label, &[]),
                styled_pick_list(options, selected, move |value| {
                    Message::AshellText(field, value)
                })
                .width(Fill),
            );
        }
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), &value)
                .on_input(move |value| Message::AshellText(field, value))
                .width(Fill),
        )
    }

    fn view_about(&self, id: window::Id) -> Element<'_, Message> {
        let mut items = column![
            text(self.tr("about-title", &[]))
                .size(26)
                .font(theme::HEADING_FONT),
            text(self.tr("about-version", &[("version", env!("CARGO_PKG_VERSION"))])),
            text(self.tr("about-schema", &[("schema", ASHELL_SCHEMA_VERSION)])),
            text(self.tr("about-niri", &[("version", NIRI_TARGET_VERSION)])),
            text(""),
            text(self.tr("about-detected", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
        ]
        .spacing(8);

        for (name, path) in [
            ("ashell-validate", self.detection.ashell_validate.as_deref()),
            ("greetd-validate", self.detection.greetd_validate.as_deref()),
            ("veila-validate", self.detection.veila_validate.as_deref()),
            ("stasis-validate", self.detection.stasis_validate.as_deref()),
            ("raffi-validate", self.detection.raffi_validate.as_deref()),
        ] {
            items = items.push(text(self.tr(
                "overview-component",
                &[
                    ("name", name),
                    (
                        "path",
                        &path.map_or_else(
                            || "not found".to_owned(),
                            |path| path.display().to_string(),
                        ),
                    ),
                ],
            )));
        }
        for component in Component::ALL {
            let name = self.component_name(component);
            match self.detection.binary(component) {
                Some(path) => {
                    items = items.push(text(self.tr(
                        "overview-component",
                        &[
                            ("name", name.as_str()),
                            ("path", &path.display().to_string()),
                        ],
                    )))
                }
                None => {
                    items = items.push(text(
                        self.tr("overview-missing", &[("name", name.as_str())]),
                    ))
                }
            }
        }

        items = items.push(text(""));
        items = items.push(
            button(text(self.tr("cancel", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::Cancel(id)),
        );

        container(items).padding(24).width(Fill).into()
    }

    fn view_preferences(&self, id: window::Id) -> Element<'_, Message> {
        let items = column![
            text(self.tr("preferences-title", &[]))
                .size(26)
                .font(theme::HEADING_FONT),
            text(self.tr("preferences-language", &[]))
                .size(18)
                .font(theme::HEADING_FONT),
            button(text(self.tr("preferences-en", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::SetLanguage("en-US".to_owned())),
            button(text(self.tr("preferences-it", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::SetLanguage("it-IT".to_owned())),
            text(format!(
                "{}: {}",
                self.tr("preferences-language", &[]),
                self.locale.tag()
            )),
            button(text(self.tr("cancel", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::Cancel(id)),
        ]
        .spacing(10);

        container(items).padding(24).width(Fill).into()
    }

    fn add_button(&mut self) {
        if let Some(form) = &mut self.ashell_form {
            form.values
                .settings
                .get_or_insert_with(Default::default)
                .custom_buttons
                .get_or_insert_with(Vec::new)
                .push(CustomButton {
                    name: Some("Button".to_owned()),
                    ..CustomButton::default()
                });
        }
        self.render_ashell_draft();
    }

    fn delete_button(&mut self, index: usize) {
        if let Some(form) = &mut self.ashell_form
            && let Some(buttons) = form
                .values
                .settings
                .as_mut()
                .and_then(|settings| settings.custom_buttons.as_mut())
            && index < buttons.len()
        {
            buttons.remove(index);
        }
        self.render_ashell_draft();
    }

    fn update_button(&mut self, index: usize, field: ButtonField, value: &str) {
        let Some(form) = &mut self.ashell_form else {
            return;
        };
        let Some(button) = form
            .values
            .settings
            .as_mut()
            .and_then(|settings| settings.custom_buttons.as_mut())
            .and_then(|buttons| buttons.get_mut(index))
        else {
            return;
        };
        let value = (!value.is_empty()).then(|| value.to_owned());
        match field {
            ButtonField::Name => button.name = value,
            ButtonField::Icon => button.icon = value,
            ButtonField::Command => button.command = value,
            ButtonField::StatusCommand => button.status_command = value,
            ButtonField::Tooltip => button.tooltip = value,
        }
        self.render_ashell_draft();
    }

    fn button_field(
        &self,
        label: &str,
        value: impl Into<String>,
        index: usize,
        field: ButtonField,
    ) -> Element<'_, Message> {
        let value: String = value.into();
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), &value)
                .on_input(move |value| Message::ButtonText(index, field, value))
                .width(Fill),
        )
    }

    fn view_buttons(&self, id: window::Id) -> Element<'_, Message> {
        let buttons = self
            .ashell_form
            .as_ref()
            .and_then(|form| form.values.settings.as_ref())
            .and_then(|settings| settings.custom_buttons.as_deref())
            .unwrap_or_default();
        let mut items = column![
            text(self.tr("settings-buttons", &[]))
                .size(22)
                .font(theme::HEADING_FONT)
        ]
        .spacing(10);
        for (index, custom_button) in buttons.iter().enumerate() {
            items = items.push(
                text(format!("#{}", index + 1))
                    .size(16)
                    .font(theme::HEADING_FONT),
            );
            items = items.push(self.button_field(
                "settings-button-name",
                custom_button.name.as_deref().unwrap_or_default(),
                index,
                ButtonField::Name,
            ));
            items = items.push(self.button_field(
                "settings-button-icon",
                custom_button.icon.as_deref().unwrap_or_default(),
                index,
                ButtonField::Icon,
            ));
            items = items.push(self.button_field(
                "settings-button-command",
                custom_button.command.as_deref().unwrap_or_default(),
                index,
                ButtonField::Command,
            ));
            items = items.push(self.button_field(
                "settings-button-status",
                custom_button.status_command.as_deref().unwrap_or_default(),
                index,
                ButtonField::StatusCommand,
            ));
            items = items.push(self.button_field(
                "settings-button-tooltip",
                custom_button.tooltip.as_deref().unwrap_or_default(),
                index,
                ButtonField::Tooltip,
            ));
            items = items.push(
                button(text(self.tr("delete", &[])))
                    .style(theme::danger_button)
                    .on_press(Message::ButtonDelete(index)),
            );
        }
        items = items.push(
            button(text(self.tr("settings-button-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::ButtonAdd),
        );
        items = items.push(
            button(text(self.tr("cancel", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::Cancel(id)),
        );
        scrollable(container(items).padding(24).width(Fill))
            .height(Fill)
            .into()
    }

    fn add_custom_module(&mut self) {
        if let Some(form) = &mut self.ashell_form {
            form.values
                .custom_modules
                .get_or_insert_with(Vec::new)
                .push(CustomModule {
                    name: Some("custom".to_owned()),
                    ..CustomModule::default()
                });
        }
        self.custom_module_generation = self.custom_module_generation.wrapping_add(1);
        self.render_ashell_draft();
    }

    fn update_custom_module(&mut self, index: usize, field: CustomModuleField, value: &str) {
        let Some(form) = &mut self.ashell_form else {
            return;
        };
        let Some(module) = form
            .values
            .custom_modules
            .as_mut()
            .and_then(|modules| modules.get_mut(index))
        else {
            return;
        };
        let value = (!value.is_empty()).then(|| value.to_owned());
        match field {
            CustomModuleField::Name => module.name = value,
            CustomModuleField::Command => module.command = value,
            CustomModuleField::Icon => module.icon = value,
            CustomModuleField::Icons => {
                module.icons = value.map(|value| {
                    value
                        .split(',')
                        .filter_map(|entry| entry.split_once('='))
                        .map(|(pattern, icon)| (pattern.trim().to_owned(), icon.trim().to_owned()))
                        .collect()
                });
            }
            CustomModuleField::ListenCommand => module.listen_cmd = value,
            CustomModuleField::Alert => module.alert = value,
            CustomModuleField::Kind => module.kind = value,
            CustomModuleField::RightClick => module.on_right_click = value,
            CustomModuleField::MiddleClick => module.on_middle_click = value,
            CustomModuleField::ScrollUp => module.on_scroll_up = value,
            CustomModuleField::ScrollDown => module.on_scroll_down = value,
        }
        self.custom_module_generation = self.custom_module_generation.wrapping_add(1);
        self.render_ashell_draft();
    }

    fn delete_custom_module(&mut self, index: usize) {
        if let Some(form) = &mut self.ashell_form
            && let Some(modules) = form.values.custom_modules.as_mut()
            && index < modules.len()
        {
            modules.remove(index);
        }
        self.custom_module_generation = self.custom_module_generation.wrapping_add(1);
        self.render_ashell_draft();
    }

    fn move_custom_module(&mut self, index: usize, direction: i32) {
        let Some(form) = &mut self.ashell_form else {
            return;
        };
        let Some(modules) = form.values.custom_modules.as_mut() else {
            return;
        };
        let target = index as i32 + direction;
        if target < 0 || target as usize >= modules.len() {
            return;
        }
        modules.swap(index, target as usize);
        self.custom_module_generation = self.custom_module_generation.wrapping_add(1);
        self.render_ashell_draft();
    }

    fn custom_text_field(
        &self,
        label: &str,
        value: impl Into<String>,
        index: usize,
        field: CustomModuleField,
    ) -> Element<'_, Message> {
        let value: String = value.into();
        if let Some(options) = field.options() {
            let options: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
            let selected = (!value.is_empty()).then_some(value);
            return self.responsive_field(
                self.tr(label, &[]),
                styled_pick_list(options, selected, move |value| {
                    Message::CustomModuleText(index, field, value)
                })
                .width(Fill),
            );
        }
        self.responsive_field(
            self.tr(label, &[]),
            styled_input(field.placeholder(), &value)
                .on_input(move |value| Message::CustomModuleText(index, field, value))
                .width(Fill),
        )
    }

    fn view_custom_modules(&self, id: window::Id) -> Element<'_, Message> {
        let modules = self
            .ashell_form
            .as_ref()
            .and_then(|form| form.values.custom_modules.as_deref())
            .unwrap_or_default();
        let mut items = column![
            text(self.tr("custom-modules", &[]))
                .size(22)
                .font(theme::HEADING_FONT),
            text(self.tr("custom-modules-hint", &[])),
        ]
        .spacing(10);
        for (index, module) in modules.iter().enumerate() {
            items = items.push(
                text(format!("#{}", index + 1))
                    .size(16)
                    .font(theme::HEADING_FONT),
            );
            items = items.push(self.custom_text_field(
                "custom-module-name",
                module.name.as_deref().unwrap_or_default(),
                index,
                CustomModuleField::Name,
            ));
            items = items.push(self.custom_text_field(
                "custom-module-command",
                module.command.as_deref().unwrap_or_default(),
                index,
                CustomModuleField::Command,
            ));
            items = items.push(self.custom_text_field(
                "custom-module-icon",
                module.icon.as_deref().unwrap_or_default(),
                index,
                CustomModuleField::Icon,
            ));
            let icons = module
                .icons
                .as_ref()
                .map(|icons| {
                    icons
                        .iter()
                        .map(|(pattern, icon)| format!("{pattern}={icon}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            items = items.push(self.custom_text_field(
                "custom-module-icons",
                icons,
                index,
                CustomModuleField::Icons,
            ));
            items = items.push(self.custom_text_field(
                "custom-module-listen",
                module.listen_cmd.as_deref().unwrap_or_default(),
                index,
                CustomModuleField::ListenCommand,
            ));
            items = items.push(self.custom_text_field(
                "custom-module-alert",
                module.alert.as_deref().unwrap_or_default(),
                index,
                CustomModuleField::Alert,
            ));
            items = items.push(self.custom_text_field(
                "custom-module-type",
                module.kind.as_deref().unwrap_or_default(),
                index,
                CustomModuleField::Kind,
            ));
            items = items.push(self.custom_text_field(
                "custom-module-right-click",
                module.on_right_click.as_deref().unwrap_or_default(),
                index,
                CustomModuleField::RightClick,
            ));
            items = items.push(self.custom_text_field(
                "custom-module-middle-click",
                module.on_middle_click.as_deref().unwrap_or_default(),
                index,
                CustomModuleField::MiddleClick,
            ));
            items = items.push(self.custom_text_field(
                "custom-module-scroll-up",
                module.on_scroll_up.as_deref().unwrap_or_default(),
                index,
                CustomModuleField::ScrollUp,
            ));
            items = items.push(self.custom_text_field(
                "custom-module-scroll-down",
                module.on_scroll_down.as_deref().unwrap_or_default(),
                index,
                CustomModuleField::ScrollDown,
            ));
            items = items.push(
                row![
                    button(text("↑")).on_press(Message::CustomModuleMove(index, -1)),
                    button(text("↓")).on_press(Message::CustomModuleMove(index, 1)),
                    button(text(self.tr("delete", &[])))
                        .style(theme::danger_button)
                        .on_press(Message::CustomModuleDelete(index)),
                ]
                .spacing(8),
            );
        }
        items = items.push(
            button(text(self.tr("custom-module-add", &[])))
                .style(theme::primary_button)
                .on_press(Message::CustomModuleAdd),
        );
        items = items.push(
            button(text(self.tr("cancel", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::Cancel(id)),
        );
        scrollable(container(items).padding(24).width(Fill))
            .height(Fill)
            .into()
    }

    fn view_module_layout(&self, id: window::Id) -> Element<'_, Message> {
        let modules = self
            .ashell_form
            .as_ref()
            .and_then(|form| form.values.modules.as_ref());
        let rows = [
            (
                "module-layout-left",
                modules.and_then(|modules| modules.left.as_ref()),
                AshellField::ModulesLeft,
            ),
            (
                "module-layout-center",
                modules.and_then(|modules| modules.center.as_ref()),
                AshellField::ModulesCenter,
            ),
            (
                "module-layout-right",
                modules.and_then(|modules| modules.right.as_ref()),
                AshellField::ModulesRight,
            ),
        ];
        let mut items = column![
            text(self.tr("module-layout", &[]))
                .size(22)
                .font(theme::HEADING_FONT),
            text(self.tr("module-layout-hint", &[])),
        ]
        .spacing(10);
        for (label, value, field) in rows {
            items = items.push(self.text_field(label, toml_display(value), field));
        }
        items = items.push(
            button(text(self.tr("cancel", &[])))
                .style(theme::sidebar_button)
                .on_press(Message::Cancel(id)),
        );
        container(items).padding(24).width(Fill).into()
    }

    fn view_confirm(&self, id: window::Id, kind: ConfirmKind) -> Element<'_, Message> {
        let (message, action) = match kind {
            ConfirmKind::Overwrite(Component::Ashell)
            | ConfirmKind::Overwrite(Component::Niri)
            | ConfirmKind::Overwrite(Component::Greetd)
            | ConfirmKind::Overwrite(Component::Regreet)
            | ConfirmKind::Overwrite(Component::Veila)
            | ConfirmKind::Overwrite(Component::Stasis)
            | ConfirmKind::Overwrite(Component::Raffi)
            | ConfirmKind::Overwrite(Component::LogNotify)
            | ConfirmKind::Overwrite(Component::Awww)
            | ConfirmKind::Overwrite(Component::AwwwSession) => (
                self.tr("confirm-overwrite", &[]),
                self.tr("confirm-overwrite-action", &[]),
            ),
            ConfirmKind::ResetDefaults(Component::Ashell)
            | ConfirmKind::ResetDefaults(Component::Niri)
            | ConfirmKind::ResetDefaults(Component::Greetd)
            | ConfirmKind::ResetDefaults(Component::Regreet)
            | ConfirmKind::ResetDefaults(Component::Veila)
            | ConfirmKind::ResetDefaults(Component::Stasis)
            | ConfirmKind::ResetDefaults(Component::Raffi)
            | ConfirmKind::ResetDefaults(Component::LogNotify)
            | ConfirmKind::ResetDefaults(Component::Awww)
            | ConfirmKind::ResetDefaults(Component::AwwwSession) => (
                self.tr("confirm-reset", &[]),
                self.tr("confirm-reset-action", &[]),
            ),
            ConfirmKind::DeleteCustomModule { .. } => (
                self.tr("confirm-delete-module", &[]),
                self.tr("confirm-delete-module-action", &[]),
            ),
            ConfirmKind::ApplyTheming => (
                self.tr("confirm-theming", &[]),
                self.tr("confirm-theming-action", &[]),
            ),
            ConfirmKind::ApplyAwwwSession => (
                self.tr("confirm-awww-session", &[]),
                self.tr("confirm-awww-session-action", &[]),
            ),
            ConfirmKind::ApplySettings => (
                self.tr("confirm-settings", &[]),
                self.tr("confirm-settings-action", &[]),
            ),
            ConfirmKind::DiscardAndQuit => (
                self.tr("confirm-discard", &[]),
                self.tr("confirm-discard-action", &[]),
            ),
        };

        let items = column![
            text(self.tr("confirm-title", &[]))
                .size(22)
                .font(theme::HEADING_FONT),
            text(message),
            row![
                button(text(self.tr("cancel", &[])))
                    .style(theme::sidebar_button)
                    .on_press(Message::Cancel(id)),
                button(text(action))
                    .style(theme::danger_button)
                    .on_press(Message::Confirm(id)),
            ]
            .spacing(8),
        ]
        .spacing(12);

        container(items).padding(24).width(Fill).into()
    }

    fn validation_text(&self, state: &ValidationState) -> String {
        match &state.result {
            Ok(report) if report.is_valid() => self.tr("validate-valid", &[]),
            Ok(_) => self.tr("validate-invalid", &[]),
            Err(error) => self.tr("validate-error", &[("error", error)]),
        }
    }

    fn component_available(&self, component: Component) -> bool {
        if component == Component::Awww {
            return self.detection.is_available(Component::Awww)
                && self.detection.is_available(Component::Niri);
        }
        self.detection.is_available(component)
    }

    fn theming_available(&self) -> bool {
        self.detection.feature_enabled(Feature::Theming)
            && self.component_available(Component::Ashell)
    }

    fn apps_available(&self) -> bool {
        self.detection.feature_enabled(Feature::Applications)
            && self.component_available(Component::Niri)
    }

    fn component_name(&self, component: Component) -> String {
        self.tr(
            match component {
                Component::Ashell => "section-ashell-title",
                Component::Niri => "section-niri-title",
                Component::Greetd => "section-greetd-title",
                Component::Regreet => "section-regreet-title",
                Component::Veila => "section-veila-title",
                Component::Stasis => "section-stasis-title",
                Component::Raffi => "section-raffi-title",
                Component::LogNotify => "section-log-notify-title",
                Component::Awww => "section-awww-title",
                Component::AwwwSession => "section-awww-session-title",
            },
            &[],
        )
    }

    fn section_available(&self) -> bool {
        match self.section {
            Section::Overview => true,
            Section::Ashell => self.detection.is_available(Component::Ashell),
            Section::Niri => self.detection.is_available(Component::Niri),
            Section::Greetd => self.detection.is_available(Component::Greetd),
            Section::Regreet => self.detection.is_available(Component::Regreet),
            Section::Veila => self.detection.is_available(Component::Veila),
            Section::Stasis => self.detection.is_available(Component::Stasis),
            Section::Raffi => self.detection.is_available(Component::Raffi),
            Section::LogNotify => self.detection.is_available(Component::LogNotify),
            Section::Awww => self.component_available(Component::Awww),
            Section::AwwwSession => self.component_available(Component::AwwwSession),
            Section::Apps => self.apps_available(),
            Section::Theming => self.theming_available(),
            Section::Settings => true,
        }
    }

    fn status_text(&self) -> String {
        let mut parts = Vec::new();
        for component in Component::ALL {
            if self.detection.is_available(component) {
                parts.push(self.component_name(component));
            } else {
                parts.push(self.tr(
                    "status-hidden",
                    &[("name", self.component_name(component).as_str())],
                ));
            }
        }
        if let Some(component) = self.section.component() {
            if self.is_dirty_for_view(component) {
                parts.push(self.tr("dirty", &[]));
            }
            if let Some(phase) = self.pending_phase(component) {
                parts.push(self.tr(
                    match phase {
                        PendingPhase::Validating => "status-validating",
                        PendingPhase::Applying => "status-applying",
                        PendingPhase::Runtime => "status-runtime",
                    },
                    &[],
                ));
            } else if let Some(state) = self.validation_for(component) {
                parts.push(self.validation_text(state));
            }
        }
        parts.push(self.tr("status-no-daemon", &[]));
        parts.join(" | ")
    }

    fn tr(&self, key: &str, args: &[(&str, &str)]) -> String {
        self.translator
            .format_args(key, args)
            .unwrap_or_else(|| key.to_owned())
    }

    fn theme(&self, _window: window::Id) -> Option<Theme> {
        Some(self.resolved_theme.clone())
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            window::close_events().map(Message::WindowClosed),
            window::close_requests().map(Message::WindowCloseRequested),
            window::events().filter_map(|(id, event)| match event {
                window::Event::Focused => Some(Message::WindowFocused(id)),
                window::Event::Resized(size) => Some(Message::WindowResized(id, size)),
                window::Event::Opened { size, .. } => Some(Message::WindowResized(id, size)),
                _ => None,
            }),
            iced::event::listen_with(window_shortcut_message),
        ];
        if !self.draft_render_pending.is_empty() {
            let generation = self.draft_edit_generation;
            subscriptions.push(
                iced::time::every(DRAFT_DEBOUNCE_INTERVAL)
                    .map(|_| Message::FlushPendingDrafts)
                    .with(generation)
                    .map(|(_, message)| message),
            );
        }
        Subscription::batch(subscriptions)
    }
}

fn parse_validation_report(result: Result<(), String>) -> ValidationReport {
    match result {
        Ok(()) => ValidationReport {
            exit_code: Some(0),
            stdout: String::new(),
            stderr: String::new(),
            truncated: false,
        },
        Err(error) => ValidationReport {
            exit_code: Some(1),
            stdout: String::new(),
            stderr: error,
            truncated: false,
        },
    }
}

fn run_validation_job(
    component: Component,
    content: &[u8],
    detection: &Detection,
    config_path: Option<&Path>,
) -> Result<ValidationReport, ValidationFailure> {
    match component {
        Component::Ashell => {
            let validator = detection
                .ashell_validate
                .as_deref()
                .ok_or(ValidationFailure::MissingBinary("ashell-validate"))?;
            validate::validate_ashell(validator, content)
                .map_err(|error| ValidationFailure::Message(error.to_string()))
        }
        Component::Niri => {
            let niri = detection
                .niri
                .as_deref()
                .ok_or(ValidationFailure::MissingBinary("niri"))?;
            match config_path {
                Some(config) => validate::validate_niri_draft(niri, config, content),
                None => validate::validate_niri(niri, content),
            }
            .map_err(|error| ValidationFailure::Message(error.to_string()))
        }
        Component::Raffi => {
            let validator = detection
                .raffi_validate
                .as_deref()
                .ok_or(ValidationFailure::MissingBinary("raffi-validate"))?;
            let report = validate::validate_raffi(validator, content)
                .map_err(|error| ValidationFailure::Message(error.to_string()))?;
            if report.exit_code == Some(0) {
                let text = String::from_utf8_lossy(content);
                return match RaffiConfig::parse(text.as_ref()) {
                    Ok(_) => Ok(report),
                    Err(error) => Ok(parse_validation_report(Err(error.to_string()))),
                };
            }
            Ok(report)
        }
        Component::Stasis => {
            let validator = detection
                .stasis_validate
                .as_deref()
                .ok_or(ValidationFailure::MissingBinary("stasis-validate"))?;
            validate::validate_stasis(validator, content)
                .map_err(|error| ValidationFailure::Message(error.to_string()))
        }
        Component::Veila => {
            let validator = detection
                .veila_validate
                .as_deref()
                .ok_or(ValidationFailure::MissingBinary("veila-validate"))?;
            match config_path {
                Some(config) => validate::validate_veila_draft(validator, config, content),
                None => validate::validate_veila(validator, content),
            }
            .map_err(|error| ValidationFailure::Message(error.to_string()))
        }
        Component::Regreet => {
            let text = String::from_utf8_lossy(content);
            Ok(parse_validation_report(
                RegreetConfig::parse(text.as_ref())
                    .map(|_| ())
                    .map_err(|error| error.to_string()),
            ))
        }
        Component::LogNotify => {
            let validator = detection
                .log_notify
                .as_deref()
                .ok_or(ValidationFailure::MissingBinary("log-notify"))?;
            let report = validate::validate_log_notify(validator, content)
                .map_err(|error| ValidationFailure::Message(error.to_string()))?;
            if report.exit_code == Some(0) {
                let text = String::from_utf8_lossy(content);
                return match LogNotifyConfig::parse(text.as_ref()) {
                    Ok(_) => Ok(report),
                    Err(error) => Ok(parse_validation_report(Err(error.to_string()))),
                };
            }
            Ok(report)
        }
        Component::Greetd => {
            let validator = detection
                .greetd_validate
                .as_deref()
                .ok_or(ValidationFailure::MissingBinary("greetd-validate"))?;
            let report = validate::validate_greetd(validator, content)
                .map_err(|error| ValidationFailure::Message(error.to_string()))?;
            if report.exit_code == Some(0) {
                let text = String::from_utf8_lossy(content);
                return match GreetdConfig::parse(text.as_ref()) {
                    Ok(_) => Ok(report),
                    Err(error) => Ok(parse_validation_report(Err(error.to_string()))),
                };
            }
            Ok(report)
        }
        Component::Awww | Component::AwwwSession => Ok(parse_validation_report(Ok(()))),
    }
}

fn run_apps_write_job(
    path: &Path,
    mutate: Box<dyn FnOnce(&mut MimeappsValues) + Send>,
) -> (AppsApplyResult, Option<MimeappsValues>) {
    let original = match guard::read(path) {
        Ok(original) => original,
        Err(error) => return (AppsApplyResult::Failed(error.to_string()), None),
    };
    let source = match String::from_utf8(original.clone()) {
        Ok(source) => source,
        Err(_) => return (AppsApplyResult::NotUtf8, None),
    };
    let config = match MimeappsConfig::parse(source) {
        Ok(config) => config,
        Err(error) => return (AppsApplyResult::Failed(error.to_string()), None),
    };
    let mut values = config.values().clone();
    mutate(&mut values);
    let proposed = match mimeapps::apply(&config, &values) {
        Ok(proposed) => proposed.into_bytes(),
        Err(error) => return (AppsApplyResult::Failed(error.to_string()), None),
    };
    let report = ValidationReport {
        exit_code: Some(0),
        stdout: String::new(),
        stderr: String::new(),
        truncated: false,
    };
    match run_apply_job(path, &original, &proposed, false, &report, None) {
        ApplyJobResult::Applied(outcome) => (
            AppsApplyResult::Applied(outcome),
            Some(applications::effective_defaults(path)),
        ),
        ApplyJobResult::ExternalChange => (AppsApplyResult::ExternalChange, None),
        ApplyJobResult::Failed(error) => (AppsApplyResult::Failed(error), None),
    }
}

fn run_apply_job(
    path: &Path,
    original: &[u8],
    draft: &[u8],
    overwrite: bool,
    report: &ValidationReport,
    privileged: Option<PrivilegedComponent>,
) -> ApplyJobResult {
    if let Some(privileged) = privileged
        && let Some(parent) = path.parent()
        && !privilege::directory_writable(parent)
    {
        return match privilege::apply_with_pkexec(privileged, path, original, draft, overwrite) {
            Ok(outcome) => ApplyJobResult::Applied(outcome),
            Err(error) => ApplyJobResult::Failed(error),
        };
    }
    let report_for_apply = report.clone();
    match apply::apply(path, original, draft, overwrite, move |_| {
        Ok(report_for_apply)
    }) {
        Ok(outcome) => ApplyJobResult::Applied(outcome),
        Err(ApplyError::ExternalChange) => ApplyJobResult::ExternalChange,
        Err(error) => ApplyJobResult::Failed(error.to_string()),
    }
}

fn theming_target_key(target: ThemingTarget) -> &'static str {
    match target {
        ThemingTarget::Gtk3 => "theming-target-gtk3",
        ThemingTarget::Gtk4 => "theming-target-gtk4",
        ThemingTarget::Gtk2 => "theming-target-gtk2",
        ThemingTarget::Qt5 => "theming-target-qt5",
        ThemingTarget::Qt6 => "theming-target-qt6",
        ThemingTarget::Kde => "theming-target-kde",
        ThemingTarget::Flatpak => "theming-target-flatpak",
        ThemingTarget::Cosmic => "theming-target-cosmic",
        ThemingTarget::Niri => "theming-target-niri",
        ThemingTarget::Environment => "theming-target-environment",
        ThemingTarget::Portal => "theming-target-portal",
        ThemingTarget::Firefox => "theming-target-firefox",
        ThemingTarget::Vscodium => "theming-target-vscodium",
        ThemingTarget::Alacritty => "theming-target-alacritty",
        ThemingTarget::Kitty => "theming-target-kitty",
        ThemingTarget::Ghostty => "theming-target-ghostty",
        ThemingTarget::Foot => "theming-target-foot",
        ThemingTarget::Wezterm => "theming-target-wezterm",
        ThemingTarget::Cava => "theming-target-cava",
        ThemingTarget::Electron => "theming-target-electron",
        ThemingTarget::Galculator => "theming-target-galculator",
        ThemingTarget::Libreoffice => "theming-target-libreoffice",
        ThemingTarget::Raffi => "theming-target-raffi",
        ThemingTarget::Veila => "theming-target-veila",
        ThemingTarget::Wayle => "theming-target-wayle",
        ThemingTarget::Dms => "theming-target-dms",
    }
}

impl Section {
    fn component(self) -> Option<Component> {
        match self {
            Self::Overview => None,
            Self::Ashell => Some(Component::Ashell),
            Self::Niri => Some(Component::Niri),
            Self::Greetd => Some(Component::Greetd),
            Self::Regreet => Some(Component::Regreet),
            Self::Veila => Some(Component::Veila),
            Self::Stasis => Some(Component::Stasis),
            Self::Raffi => Some(Component::Raffi),
            Self::LogNotify => Some(Component::LogNotify),
            Self::Awww => Some(Component::Awww),
            Self::AwwwSession => Some(Component::AwwwSession),
            Self::Apps | Self::Theming | Self::Settings => None,
        }
    }
}

fn query_niri_version(niri: &Path, timeout: Duration) -> Option<String> {
    let mut command = Command::new(niri);
    command.arg("--version");
    let captured = subprocess::run(
        &mut command,
        Limits {
            timeout,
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

fn split_quoted(value: &str) -> Vec<String> {
    niri::split_argv(value)
}

fn parse_calibration_matrix(value: &str) -> Option<Vec<f64>> {
    desktop_settings_model::niri::parse_calibration_matrix(value).ok()
}

fn parse_optional_number<T>(value: &str, name: &str) -> Result<Option<T>, String>
where
    T: std::str::FromStr,
{
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    trimmed
        .parse::<T>()
        .map(Some)
        .map_err(|_| format!("{name} needs a valid value"))
}

fn parse_optional_f64(value: &str, name: &str) -> Result<Option<f64>, String> {
    match parse_optional_number::<f64>(value, name)? {
        Some(number) if number.is_finite() => Ok(Some(number)),
        Some(_) => Err(format!("{name} must be finite")),
        None => Ok(None),
    }
}

enum ParsedSpringValue {
    DampingRatio(f64),
    Stiffness(u32),
    Epsilon(f64),
}

fn parse_required_f64(value: &str, name: &str) -> Result<f64, String> {
    parse_optional_f64(value, name)?.ok_or_else(|| format!("{name} needs a value"))
}

fn parse_required_u32(value: &str, name: &str) -> Result<u32, String> {
    parse_optional_u32(value, name)?.ok_or_else(|| format!("{name} needs a value"))
}

fn update_spring_text(
    easing_ms: &mut Option<u32>,
    easing_curve: &mut Option<String>,
    spring: &mut Option<niri::NiriSpring>,
    field: NiriAnimationField,
    value: &str,
    name: &str,
) -> Result<(), String> {
    let parsed = match field {
        NiriAnimationField::DampingRatio => {
            parse_required_f64(value, &format!("{name}.spring.damping-ratio"))
                .map(ParsedSpringValue::DampingRatio)
        }
        NiriAnimationField::Stiffness => {
            parse_required_u32(value, &format!("{name}.spring.stiffness"))
                .map(ParsedSpringValue::Stiffness)
        }
        NiriAnimationField::Epsilon => parse_required_f64(value, &format!("{name}.spring.epsilon"))
            .map(ParsedSpringValue::Epsilon),
        _ => return Ok(()),
    }?;
    *easing_ms = None;
    *easing_curve = None;
    let spring = spring.get_or_insert_with(niri::NiriSpring::template);
    match parsed {
        ParsedSpringValue::DampingRatio(value) => spring.damping_ratio = Some(value),
        ParsedSpringValue::Stiffness(value) => spring.stiffness = Some(value),
        ParsedSpringValue::Epsilon(value) => spring.epsilon = Some(value),
    }
    Ok(())
}

fn parse_optional_u32(value: &str, name: &str) -> Result<Option<u32>, String> {
    parse_optional_number::<u32>(value, name)
}

fn parse_optional_u64(value: &str, name: &str) -> Result<Option<u64>, String> {
    parse_optional_number::<u64>(value, name)
}

fn parse_optional_i32(value: &str, name: &str) -> Result<Option<i32>, String> {
    parse_optional_number::<i32>(value, name)
}

fn parse_optional_i64(value: &str, name: &str) -> Result<Option<i64>, String> {
    parse_optional_number::<i64>(value, name)
}

fn parse_optional_u8(value: &str, name: &str) -> Result<Option<u8>, String> {
    parse_optional_number::<u8>(value, name)
}

fn parse_optional_bool(value: &str, name: &str) -> Result<Option<bool>, String> {
    match parse_optional_number::<bool>(value, name) {
        Ok(value) => Ok(value),
        Err(_) => Err(format!("{name} needs true or false")),
    }
}

fn parse_required_i32(value: &str, name: &str) -> Result<i32, String> {
    value
        .trim()
        .parse::<i32>()
        .map_err(|_| format!("{name} needs an integer"))
}

fn parse_calibration_field(value: &str, name: &str) -> Result<Option<Vec<f64>>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    parse_calibration_matrix(trimmed)
        .map(Some)
        .ok_or_else(|| format!("{name} needs six finite numbers"))
}

fn parse_rule_size_field(value: &str, name: &str) -> Result<Option<NiriRuleSize>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    parse_rule_size(trimmed)
        .map(Some)
        .ok_or_else(|| format!("{name} needs fixed:N or proportion:N"))
}

fn split_actions(value: &str) -> Vec<&str> {
    let mut actions = Vec::new();
    let mut start = 0;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in value.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(delimiter) = quote {
            if character == delimiter {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            ';' => {
                actions.push(value[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    actions.push(value[start..].trim());
    actions
}

/// Bounds for one page; returns `(start, end, page_count)`.
#[doc(hidden)]
#[must_use]
pub fn page_bounds(len: usize, page: usize, size: usize) -> (usize, usize, usize) {
    let size = size.max(1);
    let pages = len.div_ceil(size);
    let page = page.min(pages.saturating_sub(1));
    let start = page * size;
    (start, (start + size).min(len), pages)
}

const THEME_COLOR_KEYS: [&str; 8] = [
    "bg_base",
    "bg_input",
    "accent",
    "accent_hover",
    "text_main",
    "text_muted",
    "selection_bg",
    "border",
];
const PREVIEW_COLOR_KEYS: [&str; 6] = [
    "bg",
    "bg_block",
    "text_main",
    "text_muted",
    "accent",
    "border",
];

fn theme_color(
    colors: &desktop_settings_model::raffi::ThemeColors,
    index: usize,
) -> Option<String> {
    match index {
        0 => colors.bg_base.clone(),
        1 => colors.bg_input.clone(),
        2 => colors.accent.clone(),
        3 => colors.accent_hover.clone(),
        4 => colors.text_main.clone(),
        5 => colors.text_muted.clone(),
        6 => colors.selection_bg.clone(),
        _ => colors.border.clone(),
    }
}

fn set_theme_color(
    colors: &mut desktop_settings_model::raffi::ThemeColors,
    index: usize,
    value: Option<String>,
) {
    match index {
        0 => colors.bg_base = value,
        1 => colors.bg_input = value,
        2 => colors.accent = value,
        3 => colors.accent_hover = value,
        4 => colors.text_main = value,
        5 => colors.text_muted = value,
        6 => colors.selection_bg = value,
        _ => colors.border = value,
    }
}

fn preview_color(
    colors: &desktop_settings_model::raffi::PreviewColors,
    index: usize,
) -> Option<String> {
    match index {
        0 => colors.bg.clone(),
        1 => colors.bg_block.clone(),
        2 => colors.text_main.clone(),
        3 => colors.text_muted.clone(),
        4 => colors.accent.clone(),
        _ => colors.border.clone(),
    }
}

fn set_preview_color(
    colors: &mut desktop_settings_model::raffi::PreviewColors,
    index: usize,
    value: Option<String>,
) {
    match index {
        0 => colors.bg = value,
        1 => colors.bg_block = value,
        2 => colors.text_main = value,
        3 => colors.text_muted = value,
        4 => colors.accent = value,
        _ => colors.border = value,
    }
}

fn corner_enabled(values: &NiriValues, corner: &str) -> bool {
    values
        .gestures
        .hot_corners
        .iter()
        .any(|item| item == corner)
}

fn set_hot_corner(values: &mut NiriValues, corner: &str, enabled: bool) {
    values.gestures.hot_corners.retain(|item| item != corner);
    if enabled {
        values.gestures.hot_corners.push(corner.to_owned());
    }
}

fn update_rule_match_text(matched: &mut NiriRuleMatch, field: NiriRuleMatchField, value: &str) {
    let text = (!value.is_empty()).then(|| value.to_owned());
    match field {
        NiriRuleMatchField::AppId => matched.app_id = text,
        NiriRuleMatchField::Title => matched.title = text,
        NiriRuleMatchField::Namespace => matched.namespace = text,
        NiriRuleMatchField::IsActive
        | NiriRuleMatchField::IsFocused
        | NiriRuleMatchField::IsActiveInColumn
        | NiriRuleMatchField::IsFloating
        | NiriRuleMatchField::IsWindowCastTarget
        | NiriRuleMatchField::IsUrgent
        | NiriRuleMatchField::AtStartup => {}
    }
}

fn update_rule_match_bool(matched: &mut NiriRuleMatch, field: NiriRuleMatchField, value: bool) {
    match field {
        NiriRuleMatchField::IsActive => matched.is_active = Some(value),
        NiriRuleMatchField::IsFocused => matched.is_focused = Some(value),
        NiriRuleMatchField::IsActiveInColumn => matched.is_active_in_column = Some(value),
        NiriRuleMatchField::IsFloating => matched.is_floating = Some(value),
        NiriRuleMatchField::IsWindowCastTarget => matched.is_window_cast_target = Some(value),
        NiriRuleMatchField::IsUrgent => matched.is_urgent = Some(value),
        NiriRuleMatchField::AtStartup => matched.at_startup = Some(value),
        NiriRuleMatchField::AppId | NiriRuleMatchField::Title | NiriRuleMatchField::Namespace => {}
    }
}

fn parse_rule_size(value: &str) -> Option<NiriRuleSize> {
    if let Some(fixed) = value.strip_prefix("fixed:") {
        let fixed = fixed.trim().parse::<u32>().ok()?;
        return Some(NiriRuleSize {
            fixed: Some(fixed),
            proportion: None,
        });
    }
    if let Some(proportion) = value.strip_prefix("proportion:") {
        let proportion = proportion.trim().parse::<f64>().ok()?;
        if !proportion.is_finite() || proportion < 0.0 {
            return None;
        }
        return Some(NiriRuleSize {
            fixed: None,
            proportion: Some(proportion),
        });
    }
    None
}

fn rule_size_text(size: Option<&NiriRuleSize>) -> String {
    let Some(size) = size else {
        return String::new();
    };
    if let Some(fixed) = size.fixed {
        format!("fixed:{fixed}")
    } else if let Some(proportion) = size.proportion {
        format!("proportion:{proportion}")
    } else {
        String::new()
    }
}

fn split_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

fn parse_curve_field(value: &str, name: &str) -> Result<Option<String>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    niri::normalize_curve(trimmed)
        .map(Some)
        .map_err(|message| format!("{name}: {message}"))
}

fn parse_gradient_field(value: &str) -> Result<Option<niri::NiriGradient>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    niri::NiriGradient::parse_spec(trimmed).map(Some)
}

fn gradient_text(gradient: Option<&niri::NiriGradient>) -> String {
    gradient.map(niri::NiriGradient::spec).unwrap_or_default()
}

fn niri_gradient_mut(
    values: &mut NiriValues,
    field: NiriField,
) -> Option<&mut Option<niri::NiriGradient>> {
    match field {
        NiriField::LayoutBorderActiveGradient => Some(&mut values.layout_border_active_gradient),
        NiriField::LayoutBorderInactiveGradient => {
            Some(&mut values.layout_border_inactive_gradient)
        }
        NiriField::LayoutBorderUrgentGradient => Some(&mut values.layout_border_urgent_gradient),
        NiriField::LayoutFocusRingActiveGradient => {
            Some(&mut values.layout_focus_ring_active_gradient)
        }
        NiriField::LayoutFocusRingInactiveGradient => {
            Some(&mut values.layout_focus_ring_inactive_gradient)
        }
        NiriField::LayoutFocusRingUrgentGradient => {
            Some(&mut values.layout_focus_ring_urgent_gradient)
        }
        NiriField::LayoutTabIndicatorActiveGradient => {
            Some(&mut values.layout_tab_indicator_active_gradient)
        }
        NiriField::LayoutTabIndicatorInactiveGradient => {
            Some(&mut values.layout_tab_indicator_inactive_gradient)
        }
        NiriField::LayoutTabIndicatorUrgentGradient => {
            Some(&mut values.layout_tab_indicator_urgent_gradient)
        }
        NiriField::LayoutInsertHintGradient => Some(&mut values.layout_insert_hint_gradient),
        _ => None,
    }
}

fn set_rule_tab_gradient(
    rule: &mut NiriWindowRule,
    gradient: Option<niri::NiriGradient>,
    slot: usize,
) {
    if gradient.is_none() {
        if let Some(tab) = &mut rule.tab_indicator {
            match slot {
                0 => tab.active_gradient = None,
                1 => tab.inactive_gradient = None,
                2 => tab.urgent_gradient = None,
                _ => {}
            }
            if tab.active_color.is_none()
                && tab.inactive_color.is_none()
                && tab.urgent_color.is_none()
                && tab.active_gradient.is_none()
                && tab.inactive_gradient.is_none()
                && tab.urgent_gradient.is_none()
            {
                rule.tab_indicator = None;
            }
        }
        return;
    }
    let tab = rule.tab_indicator.get_or_insert_with(Default::default);
    match slot {
        0 => tab.active_gradient = gradient,
        1 => tab.inactive_gradient = gradient,
        2 => tab.urgent_gradient = gradient,
        _ => {}
    }
}

fn niri_animation_mut(
    values: &mut NiriValues,
    kind: NiriAnimationKind,
) -> Option<&mut NiriAnimation> {
    match kind {
        NiriAnimationKind::WindowOpen | NiriAnimationKind::WindowClose => None,
        NiriAnimationKind::WorkspaceSwitch => Some(&mut values.animations_workspace_switch),
        NiriAnimationKind::HorizontalViewMovement => {
            Some(&mut values.animations_horizontal_view_movement)
        }
        NiriAnimationKind::WindowMovement => Some(&mut values.animations_window_movement),
        NiriAnimationKind::WindowResize => Some(&mut values.animations_window_resize),
        NiriAnimationKind::ConfigNotification => {
            Some(&mut values.animations_config_notification_open_close)
        }
        NiriAnimationKind::ExitConfirmation => {
            Some(&mut values.animations_exit_confirmation_open_close)
        }
        NiriAnimationKind::ScreenshotUi => Some(&mut values.animations_screenshot_ui_open),
        NiriAnimationKind::OverviewOpenClose => Some(&mut values.animations_overview_open_close),
        NiriAnimationKind::RecentWindowsClose => Some(&mut values.animations_recent_windows_close),
    }
}

pub const VEILA_BACKGROUND_MODES: &[&str] =
    &["bundled", "file", "gradient", "layered", "radial", "solid"];
pub const VEILA_BACKGROUND_SCALINGS: &[&str] = &["fill", "fit", "center", "tile", "stretch"];
pub const VEILA_SLIDESHOW_ORDERS: &[&str] = &["sequence", "random"];
pub const VEILA_SLIDESHOW_MODES: &[&str] = &["timed", "lock_only"];
pub const VEILA_LAYERED_BASE_MODES: &[&str] = &["gradient", "radial", "solid"];
pub const VEILA_HORIZONTAL_ALIGN: &[&str] = &["center", "left", "right"];
pub const VEILA_VERTICAL_ALIGN: &[&str] = &["top", "center", "bottom"];
pub const VEILA_FONT_STYLES: &[&str] = &["normal", "italic"];
pub const VEILA_INPUT_REVEAL_MODES: &[&str] = &["input", "full"];
pub const VEILA_REVEAL_DISPLAY_MODES: &[&str] = &["shown", "hidden"];
pub const VEILA_STATUS_DISPLAY_MODES: &[&str] = &["inline", "external", "hidden"];
pub const VEILA_CLOCK_STYLES: &[&str] = &["standard", "stacked"];
pub const VEILA_CLOCK_FORMATS: &[&str] = &["24h", "12h"];
pub const VEILA_DATE_FORMATS: &[&str] = &[
    "long",
    "iso",
    "dmy-dots",
    "ymd-dots",
    "mdy-slash",
    "dmy-slash",
    "short",
];
pub const VEILA_BACKDROP_MODES: &[&str] = &["solid", "blur"];
pub const VEILA_BACKDROP_SHOW_WHEN: &[&str] = &["always", "battery", "now_playing", "weather"];
pub const VEILA_LAYER_KINDS: &[&str] = &["text", "icon"];
pub const VEILA_OUTPUT_UI_MODES: &[&str] = &["all", "single"];
pub const VEILA_WEATHER_UNITS: &[&str] = &["celsius", "fahrenheit"];

fn mirror_veila_text_json(field: VeilaField, values: &VeilaValues, json: &mut JsonValue) {
    let lock = values.lock.as_ref();
    let (path, value): (&'static str, Option<JsonValue>) = match field {
        VeilaField::Theme => ("theme", values.theme.clone().map(JsonValue::String)),
        VeilaField::LockAcquireTimeout => (
            "lock.acquire_timeout_seconds",
            lock.and_then(|lock| lock.acquire_timeout_seconds)
                .map(JsonValue::from),
        ),
        VeilaField::LockAutoReloadDebounce => (
            "lock.auto_reload_debounce_ms",
            lock.and_then(|lock| lock.auto_reload_debounce_ms)
                .map(JsonValue::from),
        ),
        VeilaField::LockLogFilePath => (
            "lock.log_file_path",
            lock.and_then(|lock| lock.log_file_path.clone())
                .map(JsonValue::String),
        ),
        VeilaField::LockAuthBackoffBase => (
            "lock.auth_backoff_base_ms",
            lock.and_then(|lock| lock.auth_backoff_base_ms)
                .map(JsonValue::from),
        ),
        VeilaField::LockAuthBackoffMax => (
            "lock.auth_backoff_max_seconds",
            lock.and_then(|lock| lock.auth_backoff_max_seconds)
                .map(JsonValue::from),
        ),
        VeilaField::LockScreenOffSeconds => (
            "lock.screen_off_seconds",
            lock.and_then(|lock| lock.screen_off_seconds)
                .map(JsonValue::from),
        ),
        VeilaField::LockSuspendSeconds => (
            "lock.suspend_seconds",
            lock.and_then(|lock| lock.suspend_seconds)
                .map(JsonValue::from),
        ),
        VeilaField::LockAvatarPath => (
            "lock.avatar_path",
            lock.and_then(|lock| lock.avatar_path.clone())
                .map(JsonValue::String),
        ),
        VeilaField::IdleLockAfterSeconds => (
            "idle.lock_after_seconds",
            values
                .idle
                .as_ref()
                .and_then(|idle| idle.lock_after_seconds)
                .map(JsonValue::from),
        ),
        VeilaField::BatteryRefreshSeconds => (
            "battery.refresh_seconds",
            values
                .battery
                .as_ref()
                .and_then(|battery| battery.refresh_seconds)
                .map(JsonValue::from),
        ),
        VeilaField::FingerprintMaxFailed => (
            "fingerprint.max_failed_attempts",
            values
                .fingerprint
                .as_ref()
                .and_then(|fingerprint| fingerprint.max_failed_attempts)
                .map(JsonValue::from),
        ),
        VeilaField::WeatherLocation => (
            "weather.location",
            values
                .weather
                .as_ref()
                .and_then(|weather| weather.location.clone())
                .map(JsonValue::String),
        ),
        VeilaField::WeatherLatitude => (
            "weather.latitude",
            values
                .weather
                .as_ref()
                .and_then(|weather| weather.latitude)
                .map(JsonValue::from),
        ),
        VeilaField::WeatherLongitude => (
            "weather.longitude",
            values
                .weather
                .as_ref()
                .and_then(|weather| weather.longitude)
                .map(JsonValue::from),
        ),
        VeilaField::WeatherRefreshMinutes => (
            "weather.refresh_minutes",
            values
                .weather
                .as_ref()
                .and_then(|weather| weather.refresh_minutes)
                .map(JsonValue::from),
        ),
        VeilaField::WeatherUnit => (
            "weather.unit",
            values
                .weather
                .as_ref()
                .and_then(|weather| weather.unit.clone())
                .map(JsonValue::String),
        ),
        _ => return,
    };
    let _ = json_set_static(json, path, value);
}

fn mirror_veila_bool_json(field: VeilaField, values: &VeilaValues, json: &mut JsonValue) {
    let lock = values.lock.as_ref();
    let (path, value): (&'static str, Option<bool>) = match field {
        VeilaField::LockAutoReload => (
            "lock.auto_reload_config",
            lock.and_then(|lock| lock.auto_reload_config),
        ),
        VeilaField::LockLogToFile => ("lock.log_to_file", lock.and_then(|lock| lock.log_to_file)),
        VeilaField::LockHideCursor => ("lock.hide_cursor", lock.and_then(|lock| lock.hide_cursor)),
        VeilaField::LockAllowEmptyPassword => (
            "lock.allow_empty_password",
            lock.and_then(|lock| lock.allow_empty_password),
        ),
        VeilaField::LockPowerOffSecondary => (
            "lock.power_off_secondary_outputs",
            lock.and_then(|lock| lock.power_off_secondary_outputs),
        ),
        VeilaField::LockSuspendOnlyOnBattery => (
            "lock.suspend_only_on_battery",
            lock.and_then(|lock| lock.suspend_only_on_battery),
        ),
        VeilaField::LockSkipSuspendWhileMedia => (
            "lock.skip_suspend_while_media_playing",
            lock.and_then(|lock| lock.skip_suspend_while_media_playing),
        ),
        VeilaField::IdleEnabled => (
            "idle.enabled",
            values.idle.as_ref().and_then(|idle| idle.enabled),
        ),
        VeilaField::IdleLockBeforeSleep => (
            "idle.lock_before_sleep",
            values.idle.as_ref().and_then(|idle| idle.lock_before_sleep),
        ),
        VeilaField::BatteryEnabled => (
            "battery.enabled",
            values.battery.as_ref().and_then(|battery| battery.enabled),
        ),
        VeilaField::FingerprintEnabled => (
            "fingerprint.enabled",
            values
                .fingerprint
                .as_ref()
                .and_then(|fingerprint| fingerprint.enabled),
        ),
        VeilaField::WeatherEnabled => (
            "weather.enabled",
            values.weather.as_ref().and_then(|weather| weather.enabled),
        ),
        _ => return,
    };
    let _ = json_set_static(json, path, value.map(JsonValue::Bool));
}

fn validate_veila_choice(kind: &str, value: &str, allowed: &[&str]) -> Result<(), String> {
    if value.chars().any(char::is_control) {
        return Err(format!(
            "invalid Veila {kind} value: control characters are not allowed"
        ));
    }
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(format!(
            "invalid Veila {kind} value `{value}`; expected one of: {}",
            allowed.join(", ")
        ))
    }
}

fn veila_path_choices(path: &str) -> Option<&'static [&'static str]> {
    match path {
        "background.mode" => Some(VEILA_BACKGROUND_MODES),
        "background.scaling" => Some(VEILA_BACKGROUND_SCALINGS),
        "background.slideshow.order" => Some(VEILA_SLIDESHOW_ORDERS),
        "background.slideshow.mode" => Some(VEILA_SLIDESHOW_MODES),
        "background.layered.base.mode" => Some(VEILA_LAYERED_BASE_MODES),
        "visuals.input.reveal_mode" => Some(VEILA_INPUT_REVEAL_MODES),
        "visuals.clock.style" => Some(VEILA_CLOCK_STYLES),
        "visuals.clock.format" => Some(VEILA_CLOCK_FORMATS),
        "visuals.date.format" => Some(VEILA_DATE_FORMATS),
        "visuals.reveal.mode" => Some(VEILA_REVEAL_DISPLAY_MODES),
        "visuals.status.mode" => Some(VEILA_STATUS_DISPLAY_MODES),
        "visuals.outputs.ui_mode" => Some(VEILA_OUTPUT_UI_MODES),
        _ if path.ends_with(".font_style") => Some(VEILA_FONT_STYLES),
        _ if path.ends_with(".halign") => Some(VEILA_HORIZONTAL_ALIGN),
        _ if path.ends_with(".valign") => Some(VEILA_VERTICAL_ALIGN),
        _ => None,
    }
}

fn veila_row_choices(field_name: &str) -> Option<&'static [&'static str]> {
    match field_name {
        "show_when" => Some(VEILA_BACKDROP_SHOW_WHEN),
        "mode" => Some(VEILA_BACKDROP_MODES),
        "halign" => Some(VEILA_HORIZONTAL_ALIGN),
        "valign" => Some(VEILA_VERTICAL_ALIGN),
        "kind" => Some(VEILA_LAYER_KINDS),
        "font_style" => Some(VEILA_FONT_STYLES),
        _ => None,
    }
}

fn veila_row_path(base: &str, index: usize, field: &str) -> String {
    if field.is_empty() {
        format!("{base}[{index}]")
    } else {
        format!("{base}[{index}].{field}")
    }
}

#[derive(Debug, Clone)]
enum JsonPathToken {
    Key(String),
    Index(usize),
}

type VeilaPathCache = Mutex<HashMap<&'static str, Arc<[JsonPathToken]>>>;
static VEILA_PATH_TOKENS: OnceLock<VeilaPathCache> = OnceLock::new();

fn parse_json_path(path: &str) -> Vec<JsonPathToken> {
    let mut tokens = Vec::new();
    for segment in path.split('.').filter(|segment| !segment.is_empty()) {
        let mut rest = segment;
        while let Some(open) = rest.find('[') {
            if open > 0 {
                tokens.push(JsonPathToken::Key(rest[..open].to_owned()));
            }
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find(']') else {
                tokens.push(JsonPathToken::Key(rest[open..].to_owned()));
                rest = "";
                break;
            };
            match after_open[..close].parse::<usize>() {
                Ok(index) => tokens.push(JsonPathToken::Index(index)),
                Err(_) => {
                    tokens.push(JsonPathToken::Key(rest[open..].to_owned()));
                    rest = "";
                    break;
                }
            }
            rest = &after_open[close + 1..];
        }
        if !rest.is_empty() {
            tokens.push(JsonPathToken::Key(rest.to_owned()));
        }
    }
    tokens
}

fn static_json_path_tokens(path: &'static str) -> Arc<[JsonPathToken]> {
    let cache = VEILA_PATH_TOKENS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(tokens) = guard.get(path) {
        return Arc::clone(tokens);
    }
    let tokens: Arc<[JsonPathToken]> = parse_json_path(path).into();
    guard.insert(path, Arc::clone(&tokens));
    tokens
}

fn json_get_tokens<'a>(root: &'a JsonValue, tokens: &[JsonPathToken]) -> Option<&'a JsonValue> {
    let mut current = root;
    for token in tokens {
        current = match token {
            JsonPathToken::Key(key) => current.as_object()?.get(key)?,
            JsonPathToken::Index(index) => current.as_array()?.get(*index)?,
        };
    }
    Some(current)
}

fn json_get_static<'a>(root: &'a JsonValue, path: &'static str) -> Option<&'a JsonValue> {
    json_get_tokens(root, &static_json_path_tokens(path))
}

fn json_get_row<'a>(
    root: &'a JsonValue,
    base: &'static str,
    index: usize,
    field: &str,
) -> Option<&'a JsonValue> {
    let entry = json_get_static(root, base)?.as_array()?.get(index)?;
    if field.is_empty() {
        Some(entry)
    } else {
        entry.as_object()?.get(field)
    }
}

fn json_get_tokens_mut<'a>(
    root: &'a mut JsonValue,
    tokens: &[JsonPathToken],
) -> Option<&'a mut JsonValue> {
    let mut current = root;
    for token in tokens {
        current = match token {
            JsonPathToken::Key(key) => current.as_object_mut()?.get_mut(key)?,
            JsonPathToken::Index(index) => current.as_array_mut()?.get_mut(*index)?,
        };
    }
    Some(current)
}

fn json_set_static(root: &mut JsonValue, path: &'static str, value: Option<JsonValue>) -> bool {
    let tokens = static_json_path_tokens(path);
    json_set_tokens(root, &tokens, value)
}

fn json_set_tokens(
    root: &mut JsonValue,
    tokens: &[JsonPathToken],
    value: Option<JsonValue>,
) -> bool {
    let Some((first, rest)) = tokens.split_first() else {
        return false;
    };
    match first {
        JsonPathToken::Key(key) => {
            if root.is_null() {
                *root = JsonValue::Object(JsonMap::new());
            }
            let Some(object) = root.as_object_mut() else {
                return false;
            };
            if rest.is_empty() {
                match value {
                    Some(value) => {
                        object.insert(key.clone(), value);
                    }
                    None => {
                        object.remove(key);
                    }
                }
                true
            } else {
                let entry = object.entry(key.clone()).or_insert(JsonValue::Null);
                json_set_tokens(entry, rest, value)
            }
        }
        JsonPathToken::Index(index) => {
            let Some(array) = root.as_array_mut() else {
                return false;
            };
            let Some(entry) = array.get_mut(*index) else {
                return false;
            };
            if rest.is_empty() {
                *entry = value.unwrap_or(JsonValue::Null);
                true
            } else {
                json_set_tokens(entry, rest, value)
            }
        }
    }
}

fn json_set_row_static(
    root: &mut JsonValue,
    base: &'static str,
    index: usize,
    field_name: &'static str,
    value: Option<JsonValue>,
) -> bool {
    let tokens = static_json_path_tokens(base);
    let Some(entry) = json_get_tokens_mut(root, &tokens) else {
        return false;
    };
    let Some(slot) = entry.as_array_mut().and_then(|items| items.get_mut(index)) else {
        return false;
    };
    if field_name.is_empty() {
        *slot = value.unwrap_or(JsonValue::Null);
        return true;
    }
    match value {
        Some(value) => {
            if slot.is_null() {
                *slot = JsonValue::Object(JsonMap::new());
            }
            let Some(object) = slot.as_object_mut() else {
                return false;
            };
            object.insert(field_name.to_owned(), value);
            true
        }
        None => slot
            .as_object_mut()
            .is_some_and(|object| object.remove(field_name).is_some()),
    }
}

fn json_array_mut_static<'a>(
    root: &'a mut JsonValue,
    path: &'static str,
) -> Option<&'a mut Vec<JsonValue>> {
    let tokens = static_json_path_tokens(path);
    let mut current = root;
    for token in tokens.iter() {
        match token {
            JsonPathToken::Key(key) => {
                if current.is_null() {
                    *current = JsonValue::Object(JsonMap::new());
                }
                current = current
                    .as_object_mut()?
                    .entry(key.clone())
                    .or_insert(JsonValue::Null);
            }
            JsonPathToken::Index(index) => {
                current = current.as_array_mut()?.get_mut(*index)?;
            }
        }
    }
    if current.is_null() {
        *current = JsonValue::Array(Vec::new());
    }
    current.as_array_mut()
}

fn prune_json(value: &mut JsonValue) {
    match value {
        JsonValue::Object(map) => {
            map.retain(|_, entry| !entry.is_null());
            for entry in map.values_mut() {
                prune_json(entry);
            }
            map.retain(|_, entry| match entry {
                JsonValue::Object(child) => !child.is_empty(),
                JsonValue::Array(child) => !child.is_empty(),
                _ => true,
            });
        }
        JsonValue::Array(items) => {
            for item in items {
                prune_json(item);
            }
        }
        _ => {}
    }
}

fn json_value_text(value: Option<&JsonValue>) -> String {
    match value {
        Some(JsonValue::String(value)) => value.clone(),
        Some(JsonValue::Number(value)) => value.to_string(),
        Some(JsonValue::Bool(value)) => value.to_string(),
        Some(JsonValue::Array(items)) => {
            let parts = items.iter().map(ToString::to_string).collect::<Vec<_>>();
            format!("[{}]", parts.join(", "))
        }
        _ => String::new(),
    }
}

fn json_text(root: &JsonValue, path: &'static str) -> String {
    json_value_text(json_get_static(root, path))
}

fn json_row_text(root: &JsonValue, base: &'static str, index: usize, field: &str) -> String {
    json_value_text(json_get_row(root, base, index, field))
}

fn is_veila_color_path(path: &str) -> bool {
    if matches!(path, "background.color" | "background.tint") {
        return true;
    }
    if path.starts_with("background.gradient.")
        || path.starts_with("background.radial.")
        || path.starts_with("background.layered.base.gradient.")
        || path.starts_with("background.layered.base.radial.")
    {
        return matches!(
            path.rsplit('.').next(),
            Some("top_left" | "top_right" | "bottom_left" | "bottom_right" | "center" | "edge")
        );
    }
    if path == "background.layered.base.color"
        || (path.starts_with("background.layered.blobs[") && path.ends_with(".color"))
    {
        return true;
    }
    if path.starts_with("visuals.") {
        return matches!(
            path.rsplit('.').next(),
            Some(
                "color"
                    | "background_color"
                    | "border_color"
                    | "ring_color"
                    | "icon_color"
                    | "mask_color"
                    | "pending_color"
                    | "rejected_color"
                    | "major_color"
                    | "foreground"
                    | "muted"
                    | "pending"
                    | "rejected"
            )
        );
    }
    false
}

fn json_choice(root: &JsonValue, path: &'static str) -> Option<String> {
    json_get_static(root, path)
        .and_then(JsonValue::as_str)
        .map(str::to_owned)
}

fn json_row_choice(
    root: &JsonValue,
    base: &'static str,
    index: usize,
    field: &str,
) -> Option<String> {
    json_get_row(root, base, index, field)
        .and_then(JsonValue::as_str)
        .map(str::to_owned)
}

fn json_bool(root: &JsonValue, path: &'static str, default: bool) -> bool {
    json_get_static(root, path)
        .and_then(JsonValue::as_bool)
        .unwrap_or(default)
}

fn json_row_bool(
    root: &JsonValue,
    base: &'static str,
    index: usize,
    field: &str,
    default: bool,
) -> bool {
    json_get_row(root, base, index, field)
        .and_then(JsonValue::as_bool)
        .unwrap_or(default)
}

fn json_array_len(root: &JsonValue, path: &'static str) -> usize {
    json_get_static(root, path)
        .and_then(JsonValue::as_array)
        .map_or(0, Vec::len)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DependencyFingerprint {
    hash: u64,
    complete: bool,
}

fn validation_fingerprint(
    component: Component,
    draft: &[u8],
    config_path: Option<&Path>,
    detection: &Detection,
) -> ValidationFingerprint {
    let dependencies = validation_dependencies(component, draft, config_path);
    ValidationFingerprint {
        validator: validator_identity(component, detection),
        dependencies: dependencies.hash,
        dependencies_complete: dependencies.complete,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DependencySnapshot {
    Missing,
    NonRegular,
    Oversized { len: u64, modified: u128 },
    Bytes(Vec<u8>),
}

fn dependency_file_stamp(metadata: &std::fs::Metadata) -> u128 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_nanos())
}

#[cfg(unix)]
fn dependency_open_flags() -> i32 {
    // Linux open(2) flags: O_NONBLOCK, O_NOFOLLOW, and O_CLOEXEC.
    const O_NONBLOCK: i32 = 0o4000;
    const O_NOFOLLOW: i32 = 0o400000;
    const O_CLOEXEC: i32 = 0o2000000;
    O_NONBLOCK | O_NOFOLLOW | O_CLOEXEC
}

#[cfg(unix)]
fn open_dependency_file(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    options.custom_flags(dependency_open_flags());
    options.open(path)
}

#[cfg(not(unix))]
fn open_dependency_file(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::File::open(path)
}

fn dependency_open_error_is_non_regular(error: &std::io::Error) -> bool {
    #[cfg(unix)]
    {
        // ENXIO (6), ENOTDIR (20), EISDIR (21), ELOOP (40) on Linux.
        matches!(error.raw_os_error(), Some(6 | 20 | 21 | 40))
    }
    #[cfg(not(unix))]
    {
        let _ = error;
        false
    }
}

fn read_dependency_snapshot(path: &Path, remaining_bytes: &mut usize) -> DependencySnapshot {
    let mut file = match open_dependency_file(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return DependencySnapshot::Missing;
        }
        Err(error) if dependency_open_error_is_non_regular(&error) => {
            return DependencySnapshot::NonRegular;
        }
        Err(_) => return DependencySnapshot::Missing,
    };
    let metadata = match file.metadata() {
        Ok(metadata) => metadata,
        Err(_) => return DependencySnapshot::Missing,
    };
    if !metadata.is_file() {
        return DependencySnapshot::NonRegular;
    }
    let len = metadata.len();
    let max_bytes = VALIDATION_DEPENDENCY_MAX_FILE_BYTES.min(*remaining_bytes);
    if len > max_bytes as u64 {
        return DependencySnapshot::Oversized {
            len,
            modified: dependency_file_stamp(&metadata),
        };
    }
    let mut bytes = Vec::new();
    let read_limit = (max_bytes as u64).saturating_add(1);
    let read_result = {
        let mut limited = (&mut file).take(read_limit);
        limited.read_to_end(&mut bytes)
    };
    if read_result.is_err() {
        return DependencySnapshot::Missing;
    }
    if bytes.len() > max_bytes {
        return DependencySnapshot::Oversized {
            len,
            modified: dependency_file_stamp(&metadata),
        };
    }
    *remaining_bytes -= bytes.len();
    DependencySnapshot::Bytes(bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DependencyProbeOutcome {
    Cached,
    NewBytes,
    NewOther,
    LimitReached,
}

struct DependencyScan {
    files: BTreeMap<PathBuf, DependencySnapshot>,
    remaining_bytes: usize,
    complete: bool,
    limit_reached: bool,
}

impl DependencyScan {
    fn new() -> Self {
        Self {
            files: BTreeMap::new(),
            remaining_bytes: VALIDATION_DEPENDENCY_MAX_TOTAL_BYTES,
            complete: true,
            limit_reached: false,
        }
    }

    fn probe(&mut self, path: &Path) -> DependencyProbeOutcome {
        if self.files.contains_key(path) {
            return DependencyProbeOutcome::Cached;
        }
        if self.limit_reached || self.files.len() >= VALIDATION_DEPENDENCY_MAX_FILES {
            self.complete = false;
            self.limit_reached = true;
            return DependencyProbeOutcome::LimitReached;
        }
        let snapshot = read_dependency_snapshot(path, &mut self.remaining_bytes);
        if matches!(
            snapshot,
            DependencySnapshot::NonRegular | DependencySnapshot::Oversized { .. }
        ) {
            self.complete = false;
        }
        let outcome = if matches!(snapshot, DependencySnapshot::Bytes(_)) {
            DependencyProbeOutcome::NewBytes
        } else {
            DependencyProbeOutcome::NewOther
        };
        self.files.insert(path.to_path_buf(), snapshot);
        outcome
    }

    fn hash(&self) -> u64 {
        hash_dependency_files(&self.files, self.complete)
    }
}

fn hash_dependency_files(files: &BTreeMap<PathBuf, DependencySnapshot>, complete: bool) -> u64 {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for (path, snapshot) in files {
        path.hash(&mut hasher);
        match snapshot {
            DependencySnapshot::Missing => 0u8.hash(&mut hasher),
            DependencySnapshot::NonRegular => 1u8.hash(&mut hasher),
            DependencySnapshot::Oversized { len, modified } => {
                2u8.hash(&mut hasher);
                len.hash(&mut hasher);
                modified.hash(&mut hasher);
            }
            DependencySnapshot::Bytes(bytes) => {
                3u8.hash(&mut hasher);
                bytes.hash(&mut hasher);
            }
        }
    }
    if !complete {
        4u8.hash(&mut hasher);
    }
    hasher.finish()
}

fn validation_dependencies(
    component: Component,
    draft: &[u8],
    config_path: Option<&Path>,
) -> DependencyFingerprint {
    let home = env::var_os("HOME").map(PathBuf::from);
    validation_dependencies_with_home(component, draft, config_path, home.as_deref())
}

#[doc(hidden)]
#[must_use]
pub fn validation_dependencies_hash_for_test(
    component: Component,
    draft: &[u8],
    config_path: Option<&Path>,
    home: Option<&Path>,
) -> u64 {
    validation_dependencies_with_home(component, draft, config_path, home).hash
}

#[doc(hidden)]
#[must_use]
pub fn validation_dependencies_complete_for_test(
    component: Component,
    draft: &[u8],
    config_path: Option<&Path>,
    home: Option<&Path>,
) -> bool {
    validation_dependencies_with_home(component, draft, config_path, home).complete
}

fn dependency_include_base_dir(config_path: &Path) -> PathBuf {
    let parent = config_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty());
    match parent {
        Some(parent) if parent.is_absolute() => parent.to_path_buf(),
        Some(parent) => std::env::current_dir()
            .map(|cwd| cwd.join(parent))
            .unwrap_or_else(|_| parent.to_path_buf()),
        None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    }
}

fn validation_dependencies_with_home(
    component: Component,
    draft: &[u8],
    config_path: Option<&Path>,
    home: Option<&Path>,
) -> DependencyFingerprint {
    let mut scan = DependencyScan::new();
    if let Some(config_path) = config_path
        && let Ok(source) = std::str::from_utf8(draft)
    {
        let base = dependency_include_base_dir(config_path);
        match component {
            Component::Niri => {
                let mut seen = BTreeSet::new();
                collect_niri_include_dependencies(source, &base, &mut seen, &mut scan, 0);
            }
            Component::Veila => {
                let mut seen = BTreeSet::new();
                collect_veila_layer_dependencies(source, &base, home, &mut seen, &mut scan);
            }
            _ => {}
        }
    }
    DependencyFingerprint {
        hash: scan.hash(),
        complete: scan.complete,
    }
}

fn collect_niri_include_dependencies(
    source: &str,
    base: &Path,
    seen: &mut BTreeSet<PathBuf>,
    scan: &mut DependencyScan,
    depth: usize,
) {
    if depth > 32 {
        scan.complete = false;
        return;
    }
    let normalized = niri::rewrite_validation_includes(source, base);
    for value in kdl_include_values(&normalized) {
        if value.is_empty() {
            continue;
        }
        let include = Path::new(&value);
        let resolved = if include.is_absolute() {
            include.to_path_buf()
        } else {
            base.join(include)
        };
        if !seen.insert(resolved.clone()) {
            continue;
        }
        match scan.probe(&resolved) {
            DependencyProbeOutcome::NewBytes => {}
            DependencyProbeOutcome::LimitReached => return,
            DependencyProbeOutcome::Cached | DependencyProbeOutcome::NewOther => continue,
        }
        let text = match scan.files.get(&resolved) {
            Some(DependencySnapshot::Bytes(bytes)) => match std::str::from_utf8(bytes) {
                Ok(text) => text.to_owned(),
                Err(_) => continue,
            },
            _ => continue,
        };
        let parent = resolved.parent().unwrap_or(base);
        collect_niri_include_dependencies(&text, parent, seen, scan, depth + 1);
        if scan.limit_reached {
            return;
        }
    }
}

fn probe_veila_path(path: &Path, seen: &mut BTreeSet<PathBuf>, scan: &mut DependencyScan) {
    if !seen.insert(path.to_path_buf()) || scan.limit_reached {
        return;
    }
    let _ = scan.probe(path);
}

fn collect_veila_layer_dependencies(
    source: &str,
    base: &Path,
    home: Option<&Path>,
    seen: &mut BTreeSet<PathBuf>,
    scan: &mut DependencyScan,
) {
    let Ok(table) = toml::from_str::<toml::Table>(source) else {
        return;
    };
    let root = base.canonicalize().unwrap_or_else(|_| base.to_path_buf());
    if let Some(theme) = table.get("theme").and_then(toml::Value::as_str) {
        let name = theme.trim();
        if !name.is_empty()
            && name.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '-' | '_')
            })
        {
            let file_name = format!("{name}.toml");
            let local = root.join("themes").join(&file_name);
            if local.exists() {
                probe_veila_path(&local, seen, scan);
                if scan.limit_reached {
                    return;
                }
            } else {
                let mut found = false;
                if let Some(asset) = env::var_os("VEILA_ASSET_DIR")
                    && !asset.is_empty()
                {
                    let candidate = PathBuf::from(asset).join("themes").join(&file_name);
                    if candidate.exists() {
                        probe_veila_path(&candidate, seen, scan);
                        if scan.limit_reached {
                            return;
                        }
                        found = true;
                    }
                }
                if !found {
                    for dir in ["/usr/local/share/veila/themes", "/usr/share/veila/themes"] {
                        let candidate = Path::new(dir).join(&file_name);
                        if candidate.exists() {
                            probe_veila_path(&candidate, seen, scan);
                            if scan.limit_reached {
                                return;
                            }
                            found = true;
                            break;
                        }
                    }
                }
                if !found {
                    probe_veila_path(&local, seen, scan);
                    if scan.limit_reached {
                        return;
                    }
                }
            }
        }
    }
    match table.get("include") {
        Some(toml::Value::String(path)) => {
            probe_veila_include(path, home, &root, seen, scan);
        }
        Some(toml::Value::Array(items)) => {
            for item in items {
                if scan.limit_reached {
                    break;
                }
                if let Some(path) = item.as_str() {
                    probe_veila_include(path, home, &root, seen, scan);
                }
            }
        }
        _ => {}
    }
}

fn probe_veila_include(
    raw: &str,
    home: Option<&Path>,
    root: &Path,
    seen: &mut BTreeSet<PathBuf>,
    scan: &mut DependencyScan,
) {
    if raw.trim().is_empty() || scan.limit_reached {
        return;
    }
    let expanded = if let Some(rest) = raw.strip_prefix('~') {
        match home {
            Some(home) if rest.is_empty() => home.to_path_buf(),
            Some(home) => home.join(rest.trim_start_matches('/')),
            None => PathBuf::from(raw),
        }
    } else {
        PathBuf::from(raw)
    };
    let resolved = if expanded.is_absolute() {
        expanded
    } else {
        root.join(expanded)
    };
    probe_veila_path(&resolved, seen, scan);
}

fn skip_kdl_block_comment(source: &str, mut index: usize) -> usize {
    let bytes = source.as_bytes();
    let mut depth = 1usize;
    while index < bytes.len() {
        if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
            depth += 1;
            index += 2;
        } else if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
            depth -= 1;
            index += 2;
            if depth == 0 {
                return index;
            }
        } else {
            index += 1;
        }
    }
    bytes.len()
}

fn skip_kdl_parens(source: &str, mut index: usize) -> usize {
    let bytes = source.as_bytes();
    let mut depth = 1usize;
    while index < bytes.len() {
        match bytes[index] {
            b'(' => {
                depth += 1;
                index += 1;
            }
            b')' => {
                depth -= 1;
                index += 1;
                if depth == 0 {
                    return index;
                }
            }
            b'"' => {
                let (_, next) = parse_kdl_string(source, index);
                index = next.max(index + 1);
            }
            _ => index += 1,
        }
    }
    bytes.len()
}

fn is_kdl_string_start(source: &str, index: usize) -> bool {
    let bytes = source.as_bytes();
    match bytes.get(index) {
        Some(&b'"') => true,
        Some(&b'r') => {
            let mut cursor = index + 1;
            while bytes.get(cursor) == Some(&b'#') {
                cursor += 1;
            }
            bytes.get(cursor) == Some(&b'"')
        }
        _ => false,
    }
}

fn next_non_space_is_equals(source: &str, mut index: usize) -> bool {
    let bytes = source.as_bytes();
    while index < bytes.len() && matches!(bytes[index], b' ' | b'\t' | b'\r') {
        index += 1;
    }
    bytes.get(index) == Some(&b'=')
}

fn parse_kdl_escape(source: &str, cursor: &mut usize, output: &mut String) {
    let Some(character) = source[*cursor..].chars().next() else {
        return;
    };
    *cursor += character.len_utf8();
    match character {
        'n' => output.push('\n'),
        'r' => output.push('\r'),
        't' => output.push('\t'),
        'b' => output.push('\u{8}'),
        'f' => output.push('\u{c}'),
        '\\' => output.push('\\'),
        '"' => output.push('"'),
        '/' => output.push('/'),
        'u' if source[*cursor..].starts_with('{') => {
            let rest = &source[*cursor + 1..];
            if let Some(end) = rest.find('}') {
                if let Ok(code) = u32::from_str_radix(&rest[..end], 16)
                    && let Some(decoded) = char::from_u32(code)
                {
                    output.push(decoded);
                }
                *cursor += 1 + end + 1;
            }
        }
        '\n' => {
            while let Some(next) = source[*cursor..].chars().next() {
                if next.is_whitespace() {
                    *cursor += next.len_utf8();
                } else {
                    break;
                }
            }
        }
        other => output.push(other),
    }
}

fn parse_kdl_string(source: &str, start: usize) -> (String, usize) {
    let bytes = source.as_bytes();
    if bytes.get(start) == Some(&b'r') {
        let mut cursor = start + 1;
        let mut hashes = 0usize;
        while bytes.get(cursor) == Some(&b'#') {
            hashes += 1;
            cursor += 1;
        }
        if bytes.get(cursor) == Some(&b'"') {
            let content_start = cursor + 1;
            let mut search = content_start;
            while search < bytes.len() {
                if bytes[search] == b'"' {
                    let mut matched = 0usize;
                    let mut after = search + 1;
                    while matched < hashes && bytes.get(after) == Some(&b'#') {
                        matched += 1;
                        after += 1;
                    }
                    if matched == hashes {
                        return (source[content_start..search].to_owned(), after);
                    }
                }
                search += 1;
            }
            return (source[content_start..].to_owned(), bytes.len());
        }
    }
    if bytes.get(start) != Some(&b'"') {
        return (String::new(), start + 1);
    }
    let mut cursor = start + 1;
    let mut value = String::new();
    while cursor < bytes.len() {
        let Some(character) = source[cursor..].chars().next() else {
            break;
        };
        cursor += character.len_utf8();
        match character {
            '\\' => parse_kdl_escape(source, &mut cursor, &mut value),
            '"' => break,
            other => value.push(other),
        }
    }
    (value, cursor)
}

fn kdl_include_values(source: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let mut values = Vec::new();
    let mut index = 0usize;
    let mut brace_depth = 0usize;
    let mut node_start = true;
    let mut node_is_include = false;
    let mut include_needs_value = false;
    let mut property_value = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if matches!(byte, b' ' | b'\t' | b'\r') {
            index += 1;
            continue;
        }
        if byte == b'\\' && bytes.get(index + 1) == Some(&b'\n') {
            index += 2;
            continue;
        }
        if byte == b'\n' {
            index += 1;
            node_start = true;
            node_is_include = false;
            include_needs_value = false;
            property_value = false;
            continue;
        }
        if byte == b';' {
            index += 1;
            node_start = true;
            node_is_include = false;
            include_needs_value = false;
            property_value = false;
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            index += 2;
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
            index = skip_kdl_block_comment(source, index + 2);
            continue;
        }
        if byte == b'{' {
            brace_depth += 1;
            index += 1;
            node_start = false;
            include_needs_value = false;
            property_value = false;
            continue;
        }
        if byte == b'}' {
            brace_depth = brace_depth.saturating_sub(1);
            index += 1;
            node_start = false;
            include_needs_value = false;
            property_value = false;
            continue;
        }
        if byte == b'(' {
            index = skip_kdl_parens(source, index + 1);
            continue;
        }
        if byte == b'=' {
            index += 1;
            property_value = true;
            continue;
        }
        if is_kdl_string_start(source, index) {
            let (value, next) = parse_kdl_string(source, index);
            let is_property_name = next_non_space_is_equals(source, next);
            index = next.max(index + 1);
            if brace_depth == 0 && node_start {
                node_is_include = value == "include";
                include_needs_value = node_is_include;
                node_start = false;
                property_value = false;
            } else if brace_depth == 0 && node_is_include && include_needs_value {
                if property_value || is_property_name {
                    property_value = false;
                } else {
                    if !value.is_empty() {
                        values.push(value);
                    }
                    include_needs_value = false;
                    node_is_include = false;
                }
            } else if brace_depth == 0 {
                property_value = false;
            }
            continue;
        }
        let start = index;
        while index < bytes.len() {
            let byte = bytes[index];
            if matches!(
                byte,
                b' ' | b'\t'
                    | b'\r'
                    | b'\n'
                    | b';'
                    | b'{'
                    | b'}'
                    | b'('
                    | b')'
                    | b'='
                    | b'"'
                    | b'/'
                    | b'\\'
            ) {
                break;
            }
            index += 1;
        }
        if index == start {
            index += source[index..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        let token = &source[start..index];
        let is_property_name = next_non_space_is_equals(source, index);
        if brace_depth == 0 && node_start {
            node_is_include = token == "include";
            include_needs_value = node_is_include;
            node_start = false;
            property_value = false;
        } else if brace_depth == 0 && node_is_include {
            if property_value || is_property_name {
                property_value = false;
            } else if include_needs_value {
                include_needs_value = false;
                node_is_include = false;
            }
        } else if brace_depth == 0 {
            property_value = false;
        }
    }
    values
}

fn record_raw_failure<K: Ord>(
    error: Option<String>,
    first_error: &mut Option<String>,
    failed: &mut BTreeSet<K>,
    key: K,
) {
    if let Some(error) = error {
        first_error.get_or_insert(error);
        failed.insert(key);
    }
}

fn remove_and_shift_usize_map<V>(map: &mut BTreeMap<usize, V>, removed: usize) {
    let old = std::mem::take(map);
    for (index, value) in old {
        if index < removed {
            map.insert(index, value);
        } else if index > removed {
            map.insert(index - 1, value);
        }
    }
}

fn remove_and_shift_usize_set(set: &mut BTreeSet<usize>, removed: usize) {
    let old = std::mem::take(set);
    for index in old {
        if index < removed {
            set.insert(index);
        } else if index > removed {
            set.insert(index - 1);
        }
    }
}

fn remove_and_shift_row_map<V, F: Ord>(map: &mut BTreeMap<(usize, F), V>, removed: usize) {
    let old = std::mem::take(map);
    for ((row, field), value) in old {
        if row < removed {
            map.insert((row, field), value);
        } else if row > removed {
            map.insert((row - 1, field), value);
        }
    }
}

fn remove_and_shift_row_set<F: Ord>(set: &mut BTreeSet<(usize, F)>, removed: usize) {
    let old = std::mem::take(set);
    for (row, field) in old {
        if row < removed {
            set.insert((row, field));
        } else if row > removed {
            set.insert((row - 1, field));
        }
    }
}

fn ashell_raw_key(field: AshellField) -> String {
    format!("{field:?}")
}

fn greetd_raw_key(field: GreetdField) -> String {
    format!("{field:?}")
}

fn regreet_raw_key(field: RegreetField) -> String {
    format!("{field:?}")
}

fn niri_raw_key(field: NiriField) -> String {
    format!("{field:?}")
}

fn niri_easing_fields(kind: NiriAnimationKind) -> Vec<NiriField> {
    let mut fields = vec![
        NiriField::Animation(kind, NiriAnimationField::DurationMs),
        NiriField::Animation(kind, NiriAnimationField::Curve),
    ];
    match kind {
        NiriAnimationKind::WindowOpen => {
            fields.extend([NiriField::WindowOpenMs, NiriField::WindowOpenCurve]);
        }
        NiriAnimationKind::WindowClose => {
            fields.extend([NiriField::WindowCloseMs, NiriField::WindowCloseCurve]);
        }
        _ => {}
    }
    fields
}

fn niri_spring_field_kind(field: NiriField) -> Option<NiriAnimationKind> {
    match field {
        NiriField::WindowOpenSpringDampingRatio
        | NiriField::WindowOpenSpringStiffness
        | NiriField::WindowOpenSpringEpsilon => Some(NiriAnimationKind::WindowOpen),
        NiriField::WindowCloseSpringDampingRatio
        | NiriField::WindowCloseSpringStiffness
        | NiriField::WindowCloseSpringEpsilon => Some(NiriAnimationKind::WindowClose),
        NiriField::Animation(kind, NiriAnimationField::DampingRatio)
        | NiriField::Animation(kind, NiriAnimationField::Stiffness)
        | NiriField::Animation(kind, NiriAnimationField::Epsilon) => Some(kind),
        _ => None,
    }
}

fn is_image_path(path: &std::path::Path) -> bool {
    [
        "jpg", "jpeg", "png", "webp", "gif", "bmp", "jxl", "tif", "tiff",
    ]
    .iter()
    .any(|extension| {
        path.extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case(extension))
    })
}

fn toml_value_text(value: &toml::Value) -> String {
    match value {
        toml::Value::String(value) => value.clone(),
        value => value.to_string(),
    }
}

fn update_layout_part_text(
    part: &mut Option<NiriLayoutPart>,
    field: NiriLayoutField,
    value: &str,
    error: &mut Option<String>,
    workspace: bool,
) -> bool {
    if workspace && field.workspace_forbidden() {
        *error = Some(format!(
            "layout.{} is not allowed in workspace layouts",
            field.path()
        ));
        return false;
    }
    let mut next = part.clone().unwrap_or_default();
    if let Err(message) = next.set_gui_path(field.path(), value) {
        *error = Some(format!("layout.{}: {message}", field.path()));
        return false;
    }
    if next == NiriLayoutPart::default() {
        *part = None;
    } else {
        *part = Some(next);
    }
    true
}

fn update_layout_part_bool(
    part: &mut Option<NiriLayoutPart>,
    field: NiriLayoutField,
    value: bool,
    error: &mut Option<String>,
    workspace: bool,
) -> bool {
    if workspace && field.workspace_forbidden() {
        *error = Some(format!(
            "layout.{} is not allowed in workspace layouts",
            field.path()
        ));
        return false;
    }
    let mut next = part.clone().unwrap_or_default();
    if let Err(message) = next.set_path(field.path(), if value { "true" } else { "false" }) {
        *error = Some(format!("layout.{}: {message}", field.path()));
        return false;
    }
    *part = Some(next);
    true
}

fn number_text<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

fn toml_list_display(value: Option<&Vec<toml::Value>>) -> String {
    value
        .map(|values| {
            values
                .iter()
                .map(|value| match value {
                    toml::Value::String(value) => format!("\"{value}\""),
                    value => toml::to_string(value).unwrap_or_default().trim().to_owned(),
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

fn toml_display(value: Option<&toml::Value>) -> String {
    value
        .map(|value| match value {
            toml::Value::String(value) => format!("\"{value}\""),
            value => toml::to_string(value).unwrap_or_default().trim().to_owned(),
        })
        .unwrap_or_default()
}

fn parse_toml_value(value: &str) -> Result<toml::Value, String> {
    let source = format!("__value = {value}");
    let parsed =
        toml::from_str::<toml::Value>(&source).map_err(|_| "value needs valid TOML".to_owned())?;
    parsed
        .get("__value")
        .cloned()
        .ok_or_else(|| "value needs valid TOML".to_owned())
}

fn parse_optional_toml_value(value: &str, name: &str) -> Result<Option<toml::Value>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    parse_toml_value(trimmed)
        .map(Some)
        .map_err(|_| format!("{name} needs a valid TOML value"))
}

fn parse_optional_toml_array(value: &str, name: &str) -> Result<Option<Vec<toml::Value>>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    match parse_toml_value(&format!("[{trimmed}]")) {
        Ok(toml::Value::Array(values)) => Ok(Some(values)),
        Ok(_) => Err(format!("{name} needs a TOML array")),
        Err(_) => Err(format!("{name} needs a TOML array")),
    }
}

fn parse_keyboard_layout_labels(
    value: &str,
    name: &str,
) -> Result<Option<BTreeMap<String, String>>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let mut labels = BTreeMap::new();
    for entry in trimmed.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let Some((layout, label)) = entry.split_once('=') else {
            return Err(format!("{name} entry needs name=label: {entry}"));
        };
        let layout = layout.trim();
        let label = label.trim();
        if layout.is_empty() || label.is_empty() {
            return Err(format!(
                "{name} entry needs non-empty name and label: {entry}"
            ));
        }
        if labels.insert(layout.to_owned(), label.to_owned()).is_some() {
            return Err(format!("{name} has duplicate layout name: {layout}"));
        }
    }
    Ok((!labels.is_empty()).then_some(labels))
}

fn settings_path_for(
    args: &Args,
    paths: &Result<ConfigPaths, desktop_settings_core::paths::PathError>,
) -> PathBuf {
    paths
        .as_ref()
        .ok()
        .map(|paths| paths.settings_config.clone())
        .or_else(|| args.settings_config.clone())
        .unwrap_or_else(|| PathBuf::from(SETTINGS_CONFIG))
}

fn initial_settings_state(args: &Args, detection: &Detection, path: &Path) -> SettingsState {
    let loaded = SettingsState::load(path);
    if args.settings_config.is_none()
        && detection.system_config != loaded.config
        && detection.system_config != SystemConfig::defaults()
    {
        return SettingsState {
            path: detection.system_config_path().to_path_buf(),
            source: String::new(),
            original: Vec::new(),
            config: detection.system_config.clone(),
            draft: detection.system_config.clone(),
            load_error: detection.system_config_error().map(str::to_owned),
            pending: None,
            notice: None,
            error: None,
        };
    }
    loaded
}

fn feature_label_key(feature: Feature) -> &'static str {
    match feature {
        Feature::Ashell => "settings-feature-ashell-label",
        Feature::Niri => "settings-feature-niri-label",
        Feature::Greetd => "settings-feature-greetd-label",
        Feature::Regreet => "settings-feature-regreet-label",
        Feature::Veila => "settings-feature-veila-label",
        Feature::Stasis => "settings-feature-stasis-label",
        Feature::Raffi => "settings-feature-raffi-label",
        Feature::LogNotify => "settings-feature-log-notify-label",
        Feature::AwwwSession => "settings-feature-awww-session-label",
        Feature::LegacyAwww => "settings-feature-legacy-awww-label",
        Feature::Theming => "settings-feature-theming-label",
        Feature::Applications => "settings-feature-applications-label",
    }
}

fn feature_description_key(feature: Feature) -> &'static str {
    match feature {
        Feature::Ashell => "settings-feature-ashell-desc",
        Feature::Niri => "settings-feature-niri-desc",
        Feature::Greetd => "settings-feature-greetd-desc",
        Feature::Regreet => "settings-feature-regreet-desc",
        Feature::Veila => "settings-feature-veila-desc",
        Feature::Stasis => "settings-feature-stasis-desc",
        Feature::Raffi => "settings-feature-raffi-desc",
        Feature::LogNotify => "settings-feature-log-notify-desc",
        Feature::AwwwSession => "settings-feature-awww-session-desc",
        Feature::LegacyAwww => "settings-feature-legacy-awww-desc",
        Feature::Theming => "settings-feature-theming-desc",
        Feature::Applications => "settings-feature-applications-desc",
    }
}

fn overrides(args: &Args) -> PathOverrides {
    PathOverrides {
        ashell: args.ashell_config.clone(),
        niri: args.niri_config.clone(),
        greetd: args.greetd_config.clone(),
        regreet: args.regreet_config.clone(),
        veila: args.veila_config.clone(),
        stasis: args.stasis_config.clone(),
        raffi: args.raffi_config.clone(),
        log_notify: args.log_notify_config.clone(),
        settings_config: args.settings_config.clone(),
    }
}

fn initial_locale(args: &Args, preferences_path: Option<&Path>) -> Locale {
    let stored = preferences_path
        .and_then(|path| Preferences::load(path).ok())
        .and_then(|preferences| preferences.language);
    let lc_all = env::var("LC_ALL").ok();
    let lc_messages = env::var("LC_MESSAGES").ok();
    let lang = env::var("LANG").ok();
    resolve_initial_locale(
        args.lang.as_deref(),
        stored.as_deref(),
        lc_all.as_deref(),
        lc_messages.as_deref(),
        lang.as_deref(),
    )
}

/// Resolve startup locale from explicit, stored, and environment values.
#[doc(hidden)]
#[must_use]
pub fn resolve_initial_locale(
    explicit: Option<&str>,
    stored: Option<&str>,
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> Locale {
    explicit
        .and_then(Locale::from_tag)
        .or_else(|| stored.and_then(Locale::from_tag))
        .unwrap_or_else(|| Locale::resolve(None, lc_all, lc_messages, lang))
}

fn translator(locale: Locale) -> Translator {
    Translator::new(locale)
        .unwrap_or_else(|_| Translator::new(Locale::EnUs).expect("en-US catalog must load"))
}
