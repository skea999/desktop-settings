#![forbid(unsafe_code)]
//! Reusable client-side iced header bar and GTK4 appearance reader.
//!
//! The crate reads GTK4's `settings.ini` and `gtk.css` with pure Rust parsing
//! and exposes a framework-free button layout and appearance model. Its
//! optional `widget` feature adds the iced header bar widget and theme
//! conversion; without that feature the crate has no iced dependency.

pub mod gtk4;
#[cfg(feature = "widget")]
pub mod header;
pub mod layout;
#[cfg(feature = "widget")]
pub mod theme;

pub use gtk4::{Gtk4Appearance, Gtk4Colors, read_gtk4_appearance};
#[cfg(feature = "widget")]
pub use header::{HEADER_HEIGHT, HeaderBar};
pub use layout::{WindowButton, WindowButtonLayout};
#[cfg(feature = "widget")]
pub use theme::{header_bar_style, header_button_style, iced_theme};
