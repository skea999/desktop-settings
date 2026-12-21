//! Client-side window header bar drawn inside the iced application window.
//!
//! Layout follows the standard GTK/COSMIC decoration layout tokens; controls
//! issue iced window commands so the bar works under compositors such as
//! Niri that do not draw server-side title bars.

use desktop_settings_core::theming::{WindowButton, WindowButtonLayout};
use iced::widget::{button, container, mouse_area, row, text};
use iced::window;
use iced::{Alignment, Element, Fill, Length};

use crate::app::Message;
use crate::theme;

/// Header bar height in logical pixels.
pub const HEADER_HEIGHT: f32 = 40.0;

/// Render the header bar for `id` using the standard button layout.
#[must_use]
pub fn view(
    title: String,
    id: window::Id,
    layout: &WindowButtonLayout,
    radius: f32,
) -> Element<'static, Message> {
    let mut bar = row![]
        .height(Length::Fixed(HEADER_HEIGHT))
        .align_y(Alignment::Center);
    for control in &layout.left {
        bar = bar.push(button_for(*control, id));
    }
    // Press starts a window drag. Do not also bind double-click here: iced
    // dispatches press immediately, so drag and maximize would both fire on
    // the same gesture.
    let draggable = mouse_area(
        container(text(title).size(14))
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .on_press(Message::HeaderDrag(id));
    bar = bar.push(draggable);
    for control in &layout.right {
        bar = bar.push(button_for(*control, id));
    }
    container(bar)
        .width(Fill)
        .height(Length::Fixed(HEADER_HEIGHT))
        .padding([0, 6])
        .style(move |theme| theme::header_bar(theme, radius))
        .into()
}

fn button_for(control: WindowButton, id: window::Id) -> Element<'static, Message> {
    let (label, message) = match control {
        WindowButton::Minimize => ("−", Message::HeaderMinimize(id)),
        WindowButton::Maximize => ("□", Message::HeaderMaximize(id)),
        WindowButton::Close => ("✕", Message::HeaderClose(id)),
    };
    let close = control == WindowButton::Close;
    button(text(label).size(15))
        .width(Length::Fixed(32.0))
        .height(Length::Fixed(28.0))
        .padding(0)
        .style(move |theme, status| theme::header_button(theme, status, close))
        .on_press(message)
        .into()
}
