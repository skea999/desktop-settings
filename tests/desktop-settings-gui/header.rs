use iced::widget::button;
use iced::{Background, Color, Element, Theme, border::Radius};
use iced_headerbar::{WindowButton, WindowButtonLayout};

use desktop_settings_gui::header::{
    CONTROL_RADIUS, HEADER_HEIGHT, HEADER_RADIUS, HeaderBar, header_bar_style, header_button_style,
};

#[test]
fn header_bar_is_transparent_with_top_only_corners() {
    for theme in [Theme::Dark, Theme::Light] {
        let style = header_bar_style(&theme);
        assert!(style.background.is_none());
        assert_eq!(style.text_color, Some(theme.palette().text));
        assert_eq!(
            style.border.radius,
            Radius {
                top_left: HEADER_RADIUS,
                top_right: HEADER_RADIUS,
                bottom_right: 0.0,
                bottom_left: 0.0,
            }
        );
    }
    assert_eq!(HEADER_HEIGHT, 47.0);
}

#[test]
fn header_controls_use_pill_overlays() {
    let theme = Theme::Dark;
    let text = theme.palette().text;

    let active = header_button_style(&theme, button::Status::Active);
    assert!(active.background.is_none());
    assert_eq!(active.text_color, text);
    assert_eq!(active.border.radius, CONTROL_RADIUS.into());

    let hovered = header_button_style(&theme, button::Status::Hovered);
    let pressed = header_button_style(&theme, button::Status::Pressed);
    let alpha = |style: &button::Style| match style.background {
        Some(Background::Color(Color { a, .. })) => a,
        other => panic!("expected color overlay, got {other:?}"),
    };
    assert!((alpha(&hovered) - 0.10).abs() < f32::EPSILON);
    assert!((alpha(&pressed) - 0.16).abs() < f32::EPSILON);
    assert_eq!(hovered.text_color, text);
    assert_eq!(pressed.text_color, text);

    for status in [button::Status::Active, button::Status::Disabled] {
        let style = header_button_style(&theme, status);
        assert!(style.background.is_none());
    }
}

#[test]
fn header_bar_renders_title_and_window_controls() {
    #[derive(Clone)]
    enum Message {
        Drag,
        Minimize,
        Maximize,
        Close,
    }

    let layout = WindowButtonLayout {
        left: vec![WindowButton::Close, WindowButton::Close],
        right: vec![
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ],
    };
    let view: Element<'static, Message> = HeaderBar::new("Title", layout)
        .on_drag(Message::Drag)
        .on_minimize(Message::Minimize)
        .on_maximize(Message::Maximize)
        .on_close(Message::Close)
        .view();
    let _ = view;
    let bare: Element<'static, Message> =
        HeaderBar::new("Title", WindowButtonLayout::default()).view();
    let _ = bare;
}
