//! Ashell typed values and lossless TOML reader/applier.

pub mod apply;
pub mod read;
pub mod values;

pub use read::AshellConfig;
pub use values::{
    Animations, Appearance, AshellValues, Bar, Border, CustomButton, CustomModule,
    IndicatorControls, KeyboardLayout, KeyboardLocks, Logging, MediaPlayer, Menu, Modules,
    Notifications, Osd, Settings, SystemInfo, SystemInfoCpu, SystemInfoDisk, SystemInfoMemory,
    SystemInfoTemperature, Tempo, Tray, Updates, WindowTitle, Workspaces,
};
