use iced::widget::{button, pick_list, text_input};
use iced::{Background, Color, Element, Theme, border::Radius, window};
use iced_headerbar::{
    CONTROL_RADIUS, CONTROL_SIZE, HEADER_HEIGHT, HEADER_RADIUS, HeaderBar, WindowButton,
    WindowButtonLayout, header_bar_style, header_button_style,
};

use desktop_settings_gui::theme::{
    content_card, danger_button, divider, input_style, nav_button, pick_list_style, primary_button,
    sidebar_button, sidebar_panel, status_bar, window_background_style,
};

fn custom_theme() -> Theme {
    Theme::custom(
        "gtk4-test",
        iced::theme::Palette {
            background: Color::from_rgb8(0x0a, 0x0b, 0x0c),
            text: Color::from_rgb8(0x11, 0x22, 0x33),
            primary: Color::from_rgb8(0xff, 0x00, 0x00),
            success: Color::from_rgb8(0x00, 0xff, 0x00),
            warning: Color::from_rgb8(0xff, 0xff, 0x00),
            danger: Color::from_rgb8(0x00, 0x00, 0xff),
        },
    )
}

#[test]
fn header_bar_geometry_matches_cosmic_spec() {
    assert_eq!(HEADER_HEIGHT, 47.0);
    assert_eq!(HEADER_RADIUS, 12.0);
    assert_eq!(CONTROL_SIZE, 32.0);
    assert_eq!(CONTROL_RADIUS, 16.0);
}

#[test]
fn window_surface_rounds_only_the_header_corners() {
    let radius = Radius {
        top_left: HEADER_RADIUS,
        top_right: HEADER_RADIUS,
        bottom_right: 0.0,
        bottom_left: 0.0,
    };
    for theme in [Theme::Dark, Theme::Light, custom_theme()] {
        let palette = theme.palette();
        let surface = window_background_style(&theme);
        assert_eq!(surface.background, Some(palette.background.into()));
        assert_eq!(surface.text_color, Some(palette.text));
        assert_eq!(surface.border.radius, radius);

        let header = header_bar_style(&theme, HEADER_RADIUS);
        assert!(header.background.is_none());
        assert_eq!(header.text_color, Some(palette.text));
        assert_eq!(header.border.radius, radius);
    }
}

#[test]
fn visual_surface_styles_use_palette_hierarchy() {
    for theme in [Theme::Dark, Theme::Light, custom_theme()] {
        let palette = theme.extended_palette();

        let sidebar = sidebar_panel(&theme);
        assert_eq!(
            sidebar.background,
            Some(palette.background.weak.color.into())
        );
        assert_eq!(sidebar.text_color, Some(palette.background.weak.text));

        let card = content_card(&theme);
        assert_eq!(
            card.background,
            Some(palette.background.weakest.color.into())
        );
        assert_eq!(card.text_color, Some(palette.background.weakest.text));
        assert_eq!(card.border.radius, Radius::from(12.0));
        assert_eq!(card.border.width, 1.0);
        assert!(card.border.color.a < 1.0);

        let status = status_bar(&theme);
        assert_eq!(
            status.background,
            Some(palette.background.weakest.color.into())
        );
        assert!(status.text_color.is_some());

        let divider = divider(&theme);
        assert_eq!(
            divider.background,
            Some(palette.background.strong.color.into())
        );

        let active = nav_button(&theme, button::Status::Active, false);
        assert!(active.background.is_none());
        assert_eq!(active.text_color, palette.background.weak.text);

        let selected = nav_button(&theme, button::Status::Active, true);
        assert_eq!(
            selected.background,
            Some(Background::Color(palette.primary.weak.color))
        );
        assert_eq!(selected.text_color, palette.primary.weak.text);
        assert_eq!(selected.border.radius, Radius::from(8.0));

        let hovered = nav_button(&theme, button::Status::Hovered, false);
        assert_eq!(
            hovered.background,
            Some(Background::Color(palette.background.strong.color))
        );

        for style in [
            sidebar_button(&theme, button::Status::Active),
            primary_button(&theme, button::Status::Active),
            danger_button(&theme, button::Status::Active),
        ] {
            assert_eq!(style.border.radius, Radius::from(8.0));
        }
        let disabled = primary_button(&theme, button::Status::Disabled);
        match disabled.background {
            Some(Background::Color(Color { a, .. })) => {
                assert!((a - 0.45).abs() < 1e-6);
            }
            other => panic!("expected translucent disabled button, got {other:?}"),
        }

        let input = input_style(&theme, text_input::Status::Active);
        assert_eq!(input.background, palette.background.base.color.into());
        assert_eq!(input.border.radius, Radius::from(6.0));
        assert_eq!(input.border.color, palette.background.strong.color);
        let focused_input = input_style(&theme, text_input::Status::Focused { is_hovered: false });
        assert_eq!(focused_input.border.color, palette.primary.base.color);

        let pick = pick_list_style(&theme, pick_list::Status::Active);
        assert_eq!(pick.background, palette.background.base.color.into());
        assert_eq!(pick.border.radius, Radius::from(6.0));
        assert_eq!(pick.border.color, palette.background.strong.color);
        let opened_pick = pick_list_style(&theme, pick_list::Status::Opened { is_hovered: false });
        assert_eq!(opened_pick.border.color, palette.primary.base.color);
    }
}

#[test]
fn header_controls_use_pill_overlays() {
    for theme in [Theme::Dark, Theme::Light, custom_theme()] {
        let text = theme.palette().text;

        for status in [button::Status::Active, button::Status::Disabled] {
            let style = header_button_style(&theme, status, CONTROL_RADIUS);
            assert!(style.background.is_none());
            assert_eq!(style.text_color, text);
            assert_eq!(style.border.radius, CONTROL_RADIUS.into());
        }

        let hovered = header_button_style(&theme, button::Status::Hovered, CONTROL_RADIUS);
        let pressed = header_button_style(&theme, button::Status::Pressed, CONTROL_RADIUS);
        for (style, expected_alpha) in [(&hovered, 0.10), (&pressed, 0.16)] {
            assert_eq!(style.text_color, text);
            assert_eq!(style.border.radius, CONTROL_RADIUS.into());
            match style.background {
                Some(Background::Color(Color { r, g, b, a })) => {
                    assert_eq!((r, g, b), (text.r, text.g, text.b));
                    assert!((a - expected_alpha).abs() < 1e-6);
                }
                other => panic!("expected colour overlay, got {other:?}"),
            }
        }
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

    let id = window::Id::unique();
    let layout = WindowButtonLayout {
        left: vec![WindowButton::Close, WindowButton::Close],
        right: vec![
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ],
    };
    let view: Element<'static, Message> = HeaderBar::new("Title", id, layout)
        .maximized(true)
        .minimize_tooltip("Minimize (Alt+F9)")
        .maximize_tooltip("Maximize (Alt+F10)")
        .restore_tooltip("Restore (Alt+F10)")
        .close_tooltip("Close (Alt+F4)")
        .on_drag(Message::Drag)
        .on_minimize(Message::Minimize)
        .on_maximize(Message::Maximize)
        .on_close(Message::Close)
        .view();
    let _ = view;
    let partial: Element<'static, Message> =
        HeaderBar::new("Title", id, WindowButtonLayout::default())
            .on_close(Message::Close)
            .view();
    let _ = partial;
    let bare: Element<'static, Message> =
        HeaderBar::new("Title", id, WindowButtonLayout::default()).view();
    let _ = bare;
}
