//! GTK decoration layout parsing.

use iced_headerbar::{WindowButton, WindowButtonLayout};

fn assert_layout(layout: &WindowButtonLayout, left: &[WindowButton], right: &[WindowButton]) {
    assert_eq!(layout.left.as_slice(), left);
    assert_eq!(layout.right.as_slice(), right);
    for button in left.iter().chain(right) {
        assert!(layout.contains(*button));
    }
}

#[test]
fn default_layout_is_right_minimize_maximize_close() {
    let layout = WindowButtonLayout::default();
    assert_layout(
        &layout,
        &[],
        &[
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ],
    );
}

#[test]
fn parse_left_and_right_keeps_order() {
    let layout = WindowButtonLayout::parse("close,minimize:maximize").expect("valid layout");
    assert_layout(
        &layout,
        &[WindowButton::Close, WindowButton::Minimize],
        &[WindowButton::Maximize],
    );
}

#[test]
fn parse_without_colon_treats_tokens_as_right() {
    let layout = WindowButtonLayout::parse("close").expect("valid layout");
    assert_layout(&layout, &[], &[WindowButton::Close]);
}

#[test]
fn parse_ignores_unknown_tokens() {
    let layout =
        WindowButtonLayout::parse("menu,icon:minimize,spacer,close").expect("valid layout");
    assert_layout(&layout, &[], &[WindowButton::Minimize, WindowButton::Close]);
}

#[test]
fn parse_deduplicates_across_sides_and_caps_at_three() {
    let layout = WindowButtonLayout::parse("close,minimize,close:minimize,maximize,close,close")
        .expect("valid layout");
    assert_layout(
        &layout,
        &[WindowButton::Close, WindowButton::Minimize],
        &[WindowButton::Maximize],
    );
    assert_eq!(layout.left.len() + layout.right.len(), 3);
}

#[test]
fn parse_rejects_more_than_one_colon() {
    assert!(WindowButtonLayout::parse("minimize:maximize:close").is_none());
    assert!(WindowButtonLayout::parse(":minimize:close").is_none());
    assert!(WindowButtonLayout::parse("close::minimize").is_none());
}

#[test]
fn parse_rejects_layouts_without_recognized_buttons() {
    assert!(WindowButtonLayout::parse("").is_none());
    assert!(WindowButtonLayout::parse("   ").is_none());
    assert!(WindowButtonLayout::parse("menu,icon").is_none());
    assert!(WindowButtonLayout::parse(":").is_none());
    assert!(WindowButtonLayout::parse("menu:spacer").is_none());
}

#[test]
fn parse_trims_quotes_and_whitespace() {
    let layout = WindowButtonLayout::parse(" \" :minimize,close \" ").expect("quoted layout");
    assert_layout(&layout, &[], &[WindowButton::Minimize, WindowButton::Close]);
}
