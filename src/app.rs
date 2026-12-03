//! Application state and the Elm update/view cycle.

use std::collections::BTreeMap;
use std::path::Path;

use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Element, Fill, Length, Size, Subscription, Task, Theme, window};

use crate::cli::Args;
use crate::detect::{Component, Detection};

const APP_TITLE: &str = "Desktop Settings";

/// Start the iced daemon. A daemon is used because child windows are a core
/// feature; the app still runs as one process with no background service.
pub fn run(args: Args) -> iced::Result {
    iced::daemon(move || App::new(args.clone()), App::update, App::view)
        .title(APP_TITLE)
        .theme(App::theme)
        .subscription(App::subscription)
        .run()
}

#[derive(Debug)]
pub struct App {
    args: Args,
    detection: Detection,
    section: Section,
    windows: BTreeMap<window::Id, WindowKind>,
    main_window: Option<window::Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowKind {
    Main,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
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

        (
            Self {
                args,
                detection: Detection::detect(),
                section: Section::Overview,
                windows,
                main_window: Some(id),
            },
            open.map(Message::WindowOpened),
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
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
            Message::Quit => iced::exit(),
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
        let mut items = column![text(APP_TITLE).size(24), text("Phase 1 scaffold").size(12),]
            .spacing(12)
            .padding(16);

        items = items.push(
            button(text("Overview"))
                .width(Fill)
                .on_press(Message::ShowOverview),
        );

        for component in Component::ALL {
            if self.detection.is_available(component) {
                items = items.push(
                    button(text(component.label()))
                        .width(Fill)
                        .on_press(Message::SelectComponent(component)),
                );
            }
        }

        items = items.push(
            button(text("Refresh detection"))
                .width(Fill)
                .on_press(Message::RefreshDetection),
        );
        items = items.push(button(text("Quit")).width(Fill).on_press(Message::Quit));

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
                "Ashell",
                "Full ashell 0.12.1 configuration editor lands in Phase 4.",
                self.args.ashell_config.as_deref(),
            ),
            Section::Niri => self.view_placeholder(
                "Niri",
                "Ursine-parity editor and niri validate integration land in Phase 5.",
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
            text("Desktop Settings").size(32),
            text("A daemon-free configuration editor for ashell and Niri."),
            text(""),
            text("Detected components").size(20),
        ]
        .spacing(10);

        let mut found = false;
        for component in Component::ALL {
            match self.detection.binary(component) {
                Some(path) => {
                    found = true;
                    items = items.push(text(format!("{}: {}", component.label(), path.display())));
                }
                None => {
                    items = items.push(text(format!(
                        "{}: not found on PATH (section hidden)",
                        component.label()
                    )));
                }
            }
        }

        if !found {
            items = items.push(text(
                "No supported component found. Install ashell or Niri, then refresh.",
            ));
        }

        items = items.push(text(""));
        items = items.push(text(
            "Sections are hidden unless the component binary exists on PATH.",
        ));

        items.into()
    }

    fn view_placeholder(
        &self,
        title: &str,
        description: &str,
        override_path: Option<&Path>,
    ) -> Element<'_, Message> {
        let mut items = column![
            text(title.to_owned()).size(32),
            text(description.to_owned())
        ]
        .spacing(10);

        if let Some(path) = override_path {
            items = items.push(text(format!("Override path: {}", path.display())));
        }

        items.into()
    }

    fn set_detection(&mut self, detection: Detection) {
        self.detection = detection;
        if !self.section_available() {
            self.section = Section::Overview;
        }
    }

    fn section_available(&self) -> bool {
        match self.section {
            Section::Overview => true,
            Section::Ashell => self.detection.is_available(Component::Ashell),
            Section::Niri => self.detection.is_available(Component::Niri),
        }
    }

    fn status_text(&self) -> String {
        let ashell = if self.detection.is_available(Component::Ashell) {
            "ashell"
        } else {
            "ashell hidden"
        };
        let niri = if self.detection.is_available(Component::Niri) {
            "niri"
        } else {
            "niri hidden"
        };
        format!("{ashell} | {niri} | no daemon")
    }

    fn theme(&self, _window: window::Id) -> Option<Theme> {
        Some(Theme::Dark)
    }

    fn subscription(&self) -> Subscription<Message> {
        window::close_events().map(Message::WindowClosed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::Detection;

    fn app_with(detection: Detection) -> App {
        App {
            args: Args {
                ashell_config: None,
                niri_config: None,
                lang: None,
            },
            detection,
            section: Section::Overview,
            windows: BTreeMap::new(),
            main_window: None,
        }
    }

    #[test]
    fn selecting_an_unavailable_component_does_nothing() {
        let mut app = app_with(Detection::default());

        let _ = app.update(Message::SelectComponent(Component::Ashell));

        assert_eq!(app.section, Section::Overview);
    }

    #[test]
    fn selecting_an_available_component_changes_section() {
        let mut app = app_with(Detection {
            ashell: Some("/bin/ashell".into()),
            niri: None,
        });

        let _ = app.update(Message::SelectComponent(Component::Ashell));

        assert_eq!(app.section, Section::Ashell);
    }

    #[test]
    fn refresh_hides_a_section_that_disappeared() {
        let mut app = app_with(Detection {
            ashell: Some("/bin/ashell".into()),
            niri: None,
        });
        app.section = Section::Ashell;

        app.set_detection(Detection::default());

        assert_eq!(app.section, Section::Overview);
    }
}
