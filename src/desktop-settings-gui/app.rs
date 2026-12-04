//! Application state and the Elm update/view cycle.

use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};

use desktop_settings_core::detect::{Component, Detection};
use desktop_settings_core::fs::apply::{self, ApplyError};
use desktop_settings_core::fs::guard;
use desktop_settings_core::paths::{ConfigPaths, PathOverrides};
use desktop_settings_core::prefs::Preferences;
use desktop_settings_core::validate::{
    self, ASHELL_SCHEMA_VERSION, NIRI_TARGET_VERSION, ValidationReport,
};
use desktop_settings_i18n::{Locale, Translator};
use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Element, Fill, Length, Size, Subscription, Task, Theme, window};

use crate::cli::Args;
use crate::theme;

/// Start the iced daemon. A daemon is used because child windows are a core
/// feature; the app still runs as one process with no background service.
pub fn run(args: Args) -> iced::Result {
    iced::daemon(move || App::new(args.clone()), App::update, App::view)
        .title(App::window_title)
        .theme(App::theme)
        .subscription(App::subscription)
        .run()
}

pub struct App {
    args: Args,
    detection: Detection,
    section: Section,
    windows: BTreeMap<window::Id, WindowKind>,
    main_window: Option<window::Id>,
    paths: Result<ConfigPaths, desktop_settings_core::paths::PathError>,
    locale: Locale,
    translator: Translator,
    editors: BTreeMap<Component, EditorState>,
    validation: Option<ValidationState>,
}

#[derive(Debug, Clone)]
pub struct ValidationState {
    pub component: Component,
    pub result: Result<ValidationReport, String>,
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
    Confirm(ConfirmKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum ConfirmKind {
    Overwrite(Component),
    DiscardAndQuit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Overview,
    Ashell,
    Niri,
}

#[derive(Debug, Clone)]
pub enum Message {
    WindowOpened(window::Id),
    ChildOpened(window::Id, WindowKind),
    WindowClosed(window::Id),
    WindowCloseRequested(window::Id),
    RefreshDetection,
    ShowOverview,
    SelectComponent(Component),
    ValidateCurrent,
    Apply(Component),
    Reload(Component),
    SetLanguage(String),
    OpenAbout,
    OpenPreferences,
    Confirm(window::Id),
    Cancel(window::Id),
    Quit,
}

impl App {
    fn new(args: Args) -> (Self, Task<Message>) {
        let (id, open) = window::open(window::Settings {
            size: Size::new(1080.0, 720.0),
            min_size: Some(Size::new(760.0, 520.0)),
            ..window::Settings::default()
        });

        let mut windows = BTreeMap::new();
        windows.insert(id, WindowKind::Main);
        let paths = ConfigPaths::resolve(&overrides(&args));
        let locale = initial_locale(&args);

        (
            Self {
                args,
                detection: Detection::detect(),
                section: Section::Overview,
                windows,
                main_window: Some(id),
                paths,
                locale,
                translator: translator(locale),
                editors: BTreeMap::new(),
                validation: None,
            },
            open.map(Message::WindowOpened),
        )
    }

    /// Build an `App` without opening a window. Test and CLI code use this.
    #[doc(hidden)]
    #[must_use]
    pub fn for_test(args: Args, detection: Detection) -> Self {
        let paths =
            ConfigPaths::from_dirs(Some(Path::new("/nonexistent")), None, &overrides(&args));
        let locale = args
            .lang
            .as_deref()
            .and_then(Locale::from_tag)
            .unwrap_or(Locale::EnUs);
        Self {
            args,
            detection,
            section: Section::Overview,
            windows: BTreeMap::new(),
            main_window: None,
            paths,
            locale,
            translator: translator(locale),
            editors: BTreeMap::new(),
            validation: None,
        }
    }

    /// Apply one message. Exposed for tests and the app shell.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(id) => {
                self.windows.entry(id).or_insert(WindowKind::Main);
                Task::none()
            }
            Message::ChildOpened(id, kind) => {
                self.windows.insert(id, kind);
                Task::none()
            }
            Message::WindowClosed(id) => {
                self.windows.remove(&id);
                if self.main_window == Some(id) {
                    self.main_window = None;
                    iced::exit()
                } else {
                    Task::none()
                }
            }
            Message::WindowCloseRequested(id) => match self.windows.get(&id).copied() {
                Some(WindowKind::Main) if self.any_dirty() => {
                    self.open_confirm(ConfirmKind::DiscardAndQuit)
                }
                _ => window::close(id),
            },
            Message::RefreshDetection => {
                self.set_detection(Detection::detect());
                Task::none()
            }
            Message::ShowOverview => {
                self.section = Section::Overview;
                Task::none()
            }
            Message::SelectComponent(component) => {
                if self.detection.is_available(component) {
                    self.ensure_editor(component);
                    self.section = match component {
                        Component::Ashell => Section::Ashell,
                        Component::Niri => Section::Niri,
                    };
                }
                Task::none()
            }
            Message::ValidateCurrent => {
                self.validate_current();
                Task::none()
            }
            Message::Apply(component) => self.apply_component(component, false),
            Message::Reload(component) => {
                self.reload_component(component);
                Task::none()
            }
            Message::SetLanguage(tag) => {
                self.set_language(&tag);
                Task::none()
            }
            Message::OpenAbout => Self::open_child(WindowKind::About, (520.0, 420.0)),
            Message::OpenPreferences => Self::open_child(WindowKind::Preferences, (420.0, 260.0)),
            Message::Confirm(id) => self.confirm(id),
            Message::Cancel(id) => window::close(id),
            Message::Quit => {
                if self.any_dirty() {
                    self.open_confirm(ConfirmKind::DiscardAndQuit)
                } else {
                    iced::exit()
                }
            }
        }
    }

    /// Replace detection results and hide an unavailable active section.
    pub fn set_detection(&mut self, detection: Detection) {
        self.detection = detection;
        if !self.section_available() {
            self.section = Section::Overview;
        }
    }

    /// Current section, exposed for tests.
    #[must_use]
    pub fn section(&self) -> Section {
        self.section
    }

    /// Current locale, exposed for tests.
    #[must_use]
    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// Last validation result, exposed for tests.
    #[must_use]
    pub fn validation(&self) -> Option<&ValidationState> {
        self.validation.as_ref()
    }

    /// Whether one component has unsaved edits.
    #[must_use]
    pub fn is_dirty(&self, component: Component) -> bool {
        self.editors
            .get(&component)
            .is_some_and(|editor| editor.dirty)
    }

    /// Install a draft for tests and future section editors.
    #[doc(hidden)]
    pub fn set_draft(&mut self, component: Component, draft: Vec<u8>) {
        self.ensure_editor(component);
        if let Some(editor) = self.editors.get_mut(&component) {
            editor.draft = draft;
            editor.dirty = editor.draft != editor.original;
            editor.notice = None;
        }
    }

    fn open_child(kind: WindowKind, size: (f32, f32)) -> Task<Message> {
        let (_, open) = window::open(window::Settings {
            size: Size::new(size.0, size.1),
            ..window::Settings::default()
        });
        open.map(move |id| Message::ChildOpened(id, kind))
    }

    fn open_confirm(&self, kind: ConfirmKind) -> Task<Message> {
        Self::open_child(WindowKind::Confirm(kind), (460.0, 220.0))
    }

    fn confirm(&mut self, id: window::Id) -> Task<Message> {
        let Some(WindowKind::Confirm(kind)) = self.windows.get(&id).copied() else {
            return Task::none();
        };
        let close = window::close(id);
        match kind {
            ConfirmKind::Overwrite(component) => {
                Task::batch([close, self.apply_component(component, true)])
            }
            ConfirmKind::DiscardAndQuit => {
                self.editors.clear();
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
    }

    fn reload_component(&mut self, component: Component) {
        let editor = self.load_editor(component);
        self.editors.insert(component, editor);
        self.validation = None;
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
        })
    }

    fn edit_state(&mut self, component: Component) -> &mut EditorState {
        self.ensure_editor(component);
        self.editors
            .get_mut(&component)
            .expect("editor was just inserted")
    }

    fn validate_current(&mut self) {
        let Some(component) = self.section.component() else {
            return;
        };
        let editor = self.edit_state(component);
        if let Some(error) = &editor.read_error {
            self.validation = Some(ValidationState {
                component,
                result: Err(error.clone()),
            });
            return;
        }
        let draft = editor.draft.clone();
        let result = self.run_validation(component, &draft);
        self.validation = Some(ValidationState { component, result });
    }

    fn run_validation(
        &self,
        component: Component,
        content: &[u8],
    ) -> Result<ValidationReport, String> {
        match component {
            Component::Ashell => {
                let validator = self.detection.ashell_validate.as_deref().ok_or_else(|| {
                    self.tr("validate-not-found", &[("binary", "ashell-validate")])
                })?;
                validate::validate_ashell(validator, content).map_err(|error| error.to_string())
            }
            Component::Niri => {
                let niri = self
                    .detection
                    .niri
                    .as_deref()
                    .ok_or_else(|| self.tr("validate-not-found", &[("binary", "niri")]))?;
                validate::validate_niri(niri, content).map_err(|error| error.to_string())
            }
        }
    }

    fn apply_component(&mut self, component: Component, overwrite: bool) -> Task<Message> {
        self.ensure_editor(component);
        let Some(editor) = self.editors.get(&component) else {
            return Task::none();
        };
        if !editor.dirty && !overwrite {
            return Task::none();
        }
        let original = editor.original.clone();
        let draft = editor.draft.clone();
        let path = match self.component_path(component) {
            Ok(path) => path,
            Err(error) => {
                self.set_read_error(component, error);
                return Task::none();
            }
        };
        let report = match self.run_validation(component, &draft) {
            Ok(report) => report,
            Err(error) => {
                self.validation = Some(ValidationState {
                    component,
                    result: Err(error.clone()),
                });
                self.set_read_error(component, error);
                return Task::none();
            }
        };
        if !report.is_valid() {
            self.validation = Some(ValidationState {
                component,
                result: Ok(report),
            });
            return Task::none();
        }

        let report_for_apply = report.clone();
        let result = apply::apply(&path, &original, &draft, overwrite, move |_| {
            Ok(report_for_apply)
        });
        match result {
            Ok(_) => {
                let success = self.tr("apply-success", &[]);
                if let Some(editor) = self.editors.get_mut(&component) {
                    editor.original = draft;
                    editor.draft = editor.original.clone();
                    editor.dirty = false;
                    editor.read_error = None;
                    editor.notice = Some(success);
                }
                self.validation = Some(ValidationState {
                    component,
                    result: Ok(report),
                });
                Task::none()
            }
            Err(ApplyError::ExternalChange) => self.open_confirm(ConfirmKind::Overwrite(component)),
            Err(error) => {
                self.validation = Some(ValidationState {
                    component,
                    result: Err(error.to_string()),
                });
                self.set_read_error(component, error.to_string());
                Task::none()
            }
        }
    }

    fn set_read_error(&mut self, component: Component, error: String) {
        if let Some(editor) = self.editors.get_mut(&component) {
            editor.read_error = Some(error);
        }
    }

    fn any_dirty(&self) -> bool {
        self.editors.values().any(|editor| editor.dirty)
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
        if let Ok(paths) = &self.paths {
            let preferences = Preferences {
                language: Some(locale.tag().to_owned()),
            };
            let _ = preferences.save(&paths.preferences);
        }
    }

    fn window_title(&self, id: window::Id) -> String {
        match self.windows.get(&id) {
            Some(WindowKind::Main) => self.tr("app-title", &[]),
            Some(WindowKind::About) => self.tr("about-title", &[]),
            Some(WindowKind::Preferences) => self.tr("preferences-title", &[]),
            Some(WindowKind::Confirm(_)) => self.tr("confirm-title", &[]),
            None => self.tr("app-title", &[]),
        }
    }

    fn view(&self, window_id: window::Id) -> Element<'_, Message> {
        match self.windows.get(&window_id) {
            Some(WindowKind::Main) => self.view_main(),
            Some(WindowKind::About) => self.view_about(window_id),
            Some(WindowKind::Preferences) => self.view_preferences(window_id),
            Some(WindowKind::Confirm(kind)) => self.view_confirm(window_id, *kind),
            None => container(text("")).into(),
        }
    }

    fn view_main(&self) -> Element<'_, Message> {
        let sidebar = self.view_sidebar();
        let content = self.view_content();
        let status = container(text(self.status_text()))
            .padding([8, 16])
            .width(Fill);

        container(column![row![sidebar, content].height(Fill), status])
            .width(Fill)
            .height(Fill)
            .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let mut items = column![
            text(self.tr("app-title", &[])).size(24),
            text(self.tr("phase-label", &[])).size(12),
        ]
        .spacing(12)
        .padding(16);

        items = items.push(
            button(text(self.tr("nav-overview", &[])))
                .style(theme::sidebar_button)
                .width(Fill)
                .on_press(Message::ShowOverview),
        );

        for component in Component::ALL {
            if self.detection.is_available(component) {
                items = items.push(
                    button(text(self.component_name(component)))
                        .style(theme::sidebar_button)
                        .width(Fill)
                        .on_press(Message::SelectComponent(component)),
                );
            }
        }

        items = items.push(
            button(text(self.tr("nav-refresh", &[])))
                .style(theme::sidebar_button)
                .width(Fill)
                .on_press(Message::RefreshDetection),
        );
        items = items.push(
            button(text(self.tr("nav-about", &[])))
                .style(theme::sidebar_button)
                .width(Fill)
                .on_press(Message::OpenAbout),
        );
        items = items.push(
            button(text(self.tr("nav-preferences", &[])))
                .style(theme::sidebar_button)
                .width(Fill)
                .on_press(Message::OpenPreferences),
        );
        items = items.push(
            button(text(self.tr("nav-quit", &[])))
                .style(theme::sidebar_button)
                .width(Fill)
                .on_press(Message::Quit),
        );

        container(items)
            .width(Length::Fixed(230.0))
            .height(Fill)
            .padding(8)
            .into()
    }

    fn view_content(&self) -> Element<'_, Message> {
        let body: Element<'_, Message> = match self.section {
            Section::Overview => self.view_overview(),
            Section::Ashell => self.view_placeholder(
                Component::Ashell,
                self.tr("section-ashell-desc", &[]).as_str(),
                self.args.ashell_config.as_deref(),
            ),
            Section::Niri => self.view_placeholder(
                Component::Niri,
                self.tr("section-niri-desc", &[]).as_str(),
                self.args.niri_config.as_deref(),
            ),
        };

        scrollable(container(body).padding(24).width(Fill))
            .height(Fill)
            .width(Fill)
            .into()
    }

    fn view_overview(&self) -> Element<'_, Message> {
        let mut items = column![
            text(self.tr("overview-title", &[])).size(32),
            text(self.tr("overview-subtitle", &[])),
            text(""),
            text(self.tr("overview-detected", &[])).size(20),
        ]
        .spacing(10);

        let mut found = false;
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

    fn view_placeholder(
        &self,
        component: Component,
        description: &str,
        override_path: Option<&Path>,
    ) -> Element<'_, Message> {
        let editor = self.editors.get(&component);
        let dirty = editor.is_some_and(|editor| editor.dirty);
        let mut items = column![
            text(self.component_name(component)).size(32),
            text(description.to_owned())
        ]
        .spacing(10);

        if let Some(path) = override_path {
            items = items.push(text(
                self.tr("section-override", &[("path", &path.display().to_string())]),
            ));
        }
        if let Some(error) = editor.and_then(|editor| editor.read_error.as_deref()) {
            items = items.push(text(self.tr("read-error", &[("error", error)])));
        }
        items = items.push(text(if dirty {
            self.tr("dirty", &[])
        } else {
            self.tr("clean", &[])
        }));

        items = items.push(
            row![
                button(text(self.tr("validate-current", &[])))
                    .style(theme::sidebar_button)
                    .on_press(Message::ValidateCurrent),
                button(text(self.tr("apply", &[])))
                    .style(theme::primary_button)
                    .on_press_maybe(dirty.then_some(Message::Apply(component))),
                button(text(self.tr("reload", &[])))
                    .style(theme::sidebar_button)
                    .on_press(Message::Reload(component)),
            ]
            .spacing(8),
        );

        if let Some(state) = &self.validation
            && state.component == component
        {
            items = items.push(text(self.validation_text(state)));
        }
        if let Some(notice) = editor.and_then(|editor| editor.notice.as_deref()) {
            items = items.push(text(notice.to_owned()));
        }

        items.into()
    }

    fn view_about(&self, id: window::Id) -> Element<'_, Message> {
        let mut items = column![
            text(self.tr("about-title", &[])).size(28),
            text(self.tr("about-version", &[("version", env!("CARGO_PKG_VERSION"))])),
            text(self.tr("about-schema", &[("schema", ASHELL_SCHEMA_VERSION)])),
            text(self.tr("about-niri", &[("version", NIRI_TARGET_VERSION)])),
            text(""),
            text(self.tr("about-detected", &[])).size(20),
        ]
        .spacing(8);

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
            text(self.tr("preferences-title", &[])).size(28),
            text(self.tr("preferences-language", &[])).size(20),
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

    fn view_confirm(&self, id: window::Id, kind: ConfirmKind) -> Element<'_, Message> {
        let (message, action) = match kind {
            ConfirmKind::Overwrite(Component::Ashell) | ConfirmKind::Overwrite(Component::Niri) => {
                (
                    self.tr("confirm-overwrite", &[]),
                    self.tr("confirm-overwrite-action", &[]),
                )
            }
            ConfirmKind::DiscardAndQuit => (
                self.tr("confirm-discard", &[]),
                self.tr("confirm-discard-action", &[]),
            ),
        };

        let items = column![
            text(self.tr("confirm-title", &[])).size(24),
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

    fn component_name(&self, component: Component) -> String {
        self.tr(
            match component {
                Component::Ashell => "section-ashell-title",
                Component::Niri => "section-niri-title",
            },
            &[],
        )
    }

    fn section_available(&self) -> bool {
        match self.section {
            Section::Overview => true,
            Section::Ashell => self.detection.is_available(Component::Ashell),
            Section::Niri => self.detection.is_available(Component::Niri),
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
            if self.is_dirty(component) {
                parts.push(self.tr("dirty", &[]));
            }
            if let Some(state) = &self.validation
                && state.component == component
            {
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
        Some(Theme::Dark)
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            window::close_events().map(Message::WindowClosed),
            window::close_requests().map(Message::WindowCloseRequested),
        ])
    }
}

impl Section {
    fn component(self) -> Option<Component> {
        match self {
            Self::Overview => None,
            Self::Ashell => Some(Component::Ashell),
            Self::Niri => Some(Component::Niri),
        }
    }
}

fn overrides(args: &Args) -> PathOverrides {
    PathOverrides {
        ashell: args.ashell_config.clone(),
        niri: args.niri_config.clone(),
    }
}

fn initial_locale(args: &Args) -> Locale {
    let stored = ConfigPaths::resolve(&overrides(args))
        .ok()
        .and_then(|paths| Preferences::load(&paths.preferences).ok())
        .and_then(|preferences| preferences.language);
    let lc_messages = env::var("LC_MESSAGES").ok();
    let lang = env::var("LANG").ok();
    args.lang
        .as_deref()
        .and_then(Locale::from_tag)
        .or_else(|| stored.as_deref().and_then(Locale::from_tag))
        .unwrap_or_else(|| Locale::resolve(None, lc_messages.as_deref(), lang.as_deref()))
}

fn translator(locale: Locale) -> Translator {
    Translator::new(locale)
        .unwrap_or_else(|_| Translator::new(Locale::EnUs).expect("en-US catalog must load"))
}
