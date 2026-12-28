//! COSMIC-style client-side header bar for the iced windows.
//!
//! The geometry and control styling follow libcosmic's header bar: a 47 px
//! transparent surface with only its top corners rounded, a centered 14 px
//! title, and 32 px pill-shaped window controls. GTK4 still owns the palette
//! and button layout through `iced-headerbar`.

use iced::widget::{button, container, mouse_area, row, text};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Font, Length, Padding, Theme,
    border::Radius, font::Weight,
};
use iced_headerbar::{WindowButton, WindowButtonLayout};

/// Header bar height in logical pixels (COSMIC standard density).
pub const HEADER_HEIGHT: f32 = 47.0;
/// Top corner radius in logical pixels (COSMIC window radius: 8 + 4).
pub const HEADER_RADIUS: f32 = 12.0;
/// Window control hit area in logical pixels.
pub const CONTROL_SIZE: f32 = 32.0;
/// Window control pill radius in logical pixels.
pub const CONTROL_RADIUS: f32 = 16.0;

const TOP_PADDING: f32 = 7.0;
const BOTTOM_PADDING: f32 = 8.0;
const SIDE_PADDING: f32 = 7.0;
const CONTROL_SPACING: f32 = 8.0;
const CONTROL_ICON_SIZE: f32 = 16.0;
const TITLE_SIZE: f32 = 14.0;
const HOVER_ALPHA: f32 = 0.10;
const PRESSED_ALPHA: f32 = 0.16;

/// Transparent COSMIC-style header bar surface with only the top corners
/// rounded; the bottom edge stays flush with the window body.
#[must_use]
pub fn header_bar_style(theme: &Theme) -> container::Style {
    container::Style {
        background: None,
        text_color: Some(theme.palette().text),
        border: Border {
            radius: Radius {
                top_left: HEADER_RADIUS,
                top_right: HEADER_RADIUS,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// COSMIC-style pill window control: transparent at rest, a faint text-colour
/// overlay on hover, and a stronger overlay while pressed.
#[must_use]
pub fn header_button_style(theme: &Theme, status: button::Status) -> button::Style {
    let text_color = theme.palette().text;
    let alpha = match status {
        button::Status::Hovered => HOVER_ALPHA,
        button::Status::Pressed => PRESSED_ALPHA,
        button::Status::Active | button::Status::Disabled => 0.0,
    };
    let background = (alpha > 0.0).then_some({
        Background::Color(Color {
            a: alpha,
            ..text_color
        })
    });
    button::Style {
        background,
        text_color,
        border: Border {
            radius: CONTROL_RADIUS.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

/// Builder for the COSMIC-style client-side header bar.
pub struct HeaderBar<Message> {
    title: String,
    layout: WindowButtonLayout,
    on_drag: Option<Message>,
    on_minimize: Option<Message>,
    on_maximize: Option<Message>,
    on_close: Option<Message>,
}

impl<Message> HeaderBar<Message> {
    /// Create a header bar for `title` with the GTK4 window button `layout`.
    #[must_use]
    pub fn new(title: impl Into<String>, layout: WindowButtonLayout) -> Self {
        Self {
            title: title.into(),
            layout: normalize_layout(&layout),
            on_drag: None,
            on_minimize: None,
            on_maximize: None,
            on_close: None,
        }
    }

    /// Emit `message` when the title area is pressed for a window drag.
    #[must_use]
    pub fn on_drag(mut self, message: Message) -> Self {
        self.on_drag = Some(message);
        self
    }

    /// Emit `message` when the minimize control is pressed.
    #[must_use]
    pub fn on_minimize(mut self, message: Message) -> Self {
        self.on_minimize = Some(message);
        self
    }

    /// Emit `message` when the maximize control is pressed.
    #[must_use]
    pub fn on_maximize(mut self, message: Message) -> Self {
        self.on_maximize = Some(message);
        self
    }

    /// Emit `message` when the close control is pressed.
    #[must_use]
    pub fn on_close(mut self, message: Message) -> Self {
        self.on_close = Some(message);
        self
    }

    /// Render the header bar as an iced element.
    #[must_use]
    pub fn view(self) -> Element<'static, Message>
    where
        Message: Clone + 'static,
    {
        let Self {
            title,
            layout,
            on_drag,
            mut on_minimize,
            mut on_maximize,
            mut on_close,
        } = self;

        let mut left_group = row![];
        let mut left_count = 0_usize;
        for control in layout.left {
            let message =
                take_control_message(control, &mut on_minimize, &mut on_maximize, &mut on_close);
            if let Some(element) = control_button(control, message) {
                left_group = left_group.push(element);
                left_count += 1;
            }
        }

        let mut right_group = row![];
        let mut right_count = 0_usize;
        for control in layout.right {
            let message =
                take_control_message(control, &mut on_minimize, &mut on_maximize, &mut on_close);
            if let Some(element) = control_button(control, message) {
                right_group = right_group.push(element);
                right_count += 1;
            }
        }

        let left_group = left_group.spacing(CONTROL_SPACING);
        let right_group = right_group.spacing(CONTROL_SPACING);
        let max_count = left_count.max(right_count);
        let slot_width = if max_count == 0 {
            0.0
        } else {
            max_count as f32 * CONTROL_SIZE + (max_count - 1) as f32 * CONTROL_SPACING
        };
        let left_slot = container(left_group)
            .width(Length::Fixed(slot_width))
            .height(Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::Center);
        let right_slot = container(right_group)
            .width(Length::Fixed(slot_width))
            .height(Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::Center);
        let title_area = container(text(title).size(TITLE_SIZE).font(Font {
            weight: Weight::Bold,
            ..Font::DEFAULT
        }))
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .clip(true);
        let center: Element<'static, Message> = match on_drag {
            Some(message) => mouse_area(title_area).on_press(message).into(),
            None => title_area.into(),
        };
        let bar = row![left_slot, center, right_slot]
            .height(Fill)
            .align_y(Alignment::Center);
        container(bar)
            .width(Fill)
            .height(Length::Fixed(HEADER_HEIGHT))
            .padding(Padding {
                top: TOP_PADDING,
                right: SIDE_PADDING,
                bottom: BOTTOM_PADDING,
                left: SIDE_PADDING,
            })
            .style(header_bar_style)
            .into()
    }
}

fn normalize_layout(layout: &WindowButtonLayout) -> WindowButtonLayout {
    let mut seen = [false; 3];
    let mut left = Vec::new();
    let mut right = Vec::new();
    for button in &layout.left {
        push_unique(*button, &mut seen, &mut left);
    }
    for button in &layout.right {
        push_unique(*button, &mut seen, &mut right);
    }
    WindowButtonLayout { left, right }
}

fn push_unique(button: WindowButton, seen: &mut [bool; 3], out: &mut Vec<WindowButton>) {
    let index = match button {
        WindowButton::Minimize => 0,
        WindowButton::Maximize => 1,
        WindowButton::Close => 2,
    };
    if !seen[index] && seen.iter().filter(|seen| **seen).count() < 3 {
        seen[index] = true;
        out.push(button);
    }
}

fn take_control_message<Message>(
    control: WindowButton,
    on_minimize: &mut Option<Message>,
    on_maximize: &mut Option<Message>,
    on_close: &mut Option<Message>,
) -> Option<Message> {
    match control {
        WindowButton::Minimize => on_minimize.take(),
        WindowButton::Maximize => on_maximize.take(),
        WindowButton::Close => on_close.take(),
    }
}

fn control_button<Message: Clone + 'static>(
    control: WindowButton,
    message: Option<Message>,
) -> Option<Element<'static, Message>> {
    let message = message?;
    let (label, size) = match control {
        WindowButton::Minimize => ("−", CONTROL_ICON_SIZE),
        WindowButton::Maximize => ("□", CONTROL_ICON_SIZE - 1.0),
        WindowButton::Close => ("✕", CONTROL_ICON_SIZE - 1.0),
    };
    Some(
        button(text(label).size(size))
            .width(Length::Fixed(CONTROL_SIZE))
            .height(Length::Fixed(CONTROL_SIZE))
            .padding(0)
            .style(header_button_style)
            .on_press(message)
            .into(),
    )
}
