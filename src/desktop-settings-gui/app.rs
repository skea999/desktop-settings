//! Application state and the Elm update/view cycle.

use std::collections::BTreeMap;
use std::env;
use std::path::Path;

use desktop_settings_core::detect::{Component, Detection};
use desktop_settings_core::fs::guard;
use desktop_settings_core::paths::{ConfigPaths, PathOverrides};
use desktop_settings_core::prefs::Preferences;
use desktop_settings_core::validate::{self, ValidationReport};
use desktop_settings_i18n::{Locale, Translator};
use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Element, Fill, Length, Size, Subscription, Task, Theme, window};

use crate::cli::Args;

/// Start the iced daemon. A daemon is used because child windows are a core
/// feature; the app still runs as one process with no background service.
pub fn run(args: Args) -> iced::Result {
    let title = translator(initial_locale(&args)).text("app-title");
    iced::daemon(move || App::new(args.clone()), App::update, App::view)
        .title(move |_: &App, _: window::Id| title.clone())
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
    validation: Option<ValidationState>,
}

#[derive(Debug, Clone)]
pub struct ValidationState {
    pub component: Component,
    pub result: Result<ValidationReport, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowKind {
    Main,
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
    WindowClosed(window::Id),
    RefreshDetection,
    ShowOverview,
    SelectComponent(Component),
    ValidateCurrent,
    SetLanguage(String),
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
            validation: None,
        }
    }

    /// Apply one message. Exposed for tests and the app shell.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(_) => Task::none(),
            Message::WindowClosed(id) => {
                self.windows.remove(&id);
                if self.main_window == Some(id) {
                    self.main_window = None;
                    iced::exit()
                } else {
                    Task::none()
                }
            }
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
            Message::SetLanguage(tag) => {
                self.set_language(&tag);
                Task::none()
            }
            Message::Quit => iced::exit(),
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

    fn validate_current(&mut self) {
        let Some(component) = self.section.component() else {
            return;
        };
        let path = match &self.paths {
            Ok(paths) => match component {
                Component::Ashell => paths.ashell.clone(),
                Component::Niri => paths.niri.clone(),
            },
            Err(error) => {
                self.validation = Some(ValidationState {
                    component,
                    result: Err(error.to_string()),
                });
                return;
            }
        };
        let result = self.run_validation(component, &path);
        self.validation = Some(ValidationState { component, result });
    }

    fn run_validation(
        &self,
        component: Component,
        path: &Path,
    ) -> Result<ValidationReport, String> {
        let source = guard::read(path).map_err(|error| error.to_string())?;
        match component {
            Component::Ashell => {
                let validator = self.detection.ashell_validate.as_deref().ok_or_else(|| {
                    self.tr("validate-not-found", &[("binary", "ashell-validate")])
                })?;
                validate::validate_ashell(validator, &source).map_err(|error| error.to_string())
            }
            Component::Niri => {
                let niri = self
                    .detection
                    .niri
                    .as_deref()
                    .ok_or_else(|| self.tr("validate-not-found", &[("binary", "niri")]))?;
                validate::validate_niri(niri, &source).map_err(|error| error.to_string())
            }
        }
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

    fn view(&self, window_id: window::Id) -> Element<'_, Message> {
        if !matches!(self.windows.get(&window_id), Some(WindowKind::Main)) {
            return container(text("")).into();
        }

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
                .width(Fill)
                .on_press(Message::ShowOverview),
        );

        for component in Component::ALL {
            if self.detection.is_available(component) {
                items = items.push(
                    button(text(self.component_name(component)))
                        .width(Fill)
                        .on_press(Message::SelectComponent(component)),
                );
            }
        }

        items = items.push(
            button(text(self.tr("nav-refresh", &[])))
                .width(Fill)
                .on_press(Message::RefreshDetection),
        );
        items = items.push(
            button(text(self.tr("nav-quit", &[])))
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

        items = items.push(
            button(text(self.tr("validate-current", &[]))).on_press(Message::ValidateCurrent),
        );
        if let Some(state) = &self.validation
            && state.component == component
        {
            items = items.push(text(self.validation_text(state)));
        }

        items.into()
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
        if let Some(state) = &self.validation
            && state.component == self.section.component().unwrap_or(Component::Ashell)
        {
            parts.push(self.validation_text(state));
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
        window::close_events().map(Message::WindowClosed)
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
