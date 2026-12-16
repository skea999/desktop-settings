//! Veila typed values and lossless TOML reader/applier.

pub mod apply;
pub mod color;
pub mod read;
mod validation;
pub mod values;
pub mod visuals;

pub use color::Color;
pub use read::VeilaConfig;
pub use values::{
    Background, BackgroundOutput, Battery, Fingerprint, Gradient, Idle, Layered, LayeredBase,
    LayeredBlob, Lock, NowPlaying, Radial, Slideshow, VeilaValues, Weather,
};
pub use visuals::{
    AvatarVisual, BackdropVisual, BatteryVisual, CapsLockVisual, ClockVisual, DateVisual,
    EyeVisual, GridVisual, InputVisual, KeyboardVisual, LayerVisual, NowPlayingArtworkVisual,
    NowPlayingTextVisual, NowPlayingVisual, OutputsVisual, PaletteVisual, PlaceholderVisual,
    PowerButtonVisual, PowerStatusVisual, PowerVisual, RevealVisual, StatusVisual, UsernameVisual,
    Visuals, WeatherIconVisual, WeatherLocationVisual, WeatherTemperatureVisual, WeatherVisual,
    WidgetPosition,
};
