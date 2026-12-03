#![forbid(unsafe_code)]
//! desktop-settings: a daemon-free settings GUI for ashell and Niri.

pub mod app;
pub mod cli;
pub mod detect;

pub use cli::Args;

/// Run the application.
pub fn run(args: Args) -> iced::Result {
    app::run(args)
}
