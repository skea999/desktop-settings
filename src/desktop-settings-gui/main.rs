#![forbid(unsafe_code)]

use clap::Parser;
use desktop_settings_gui::Args;

fn main() -> iced::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let args = Args::parse();
    desktop_settings_gui::run(args)
}
