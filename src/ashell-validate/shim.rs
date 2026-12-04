//! Small local shims for upstream types that live outside `config.rs`.
//!
//! The upstream `ashell` binary imports these from `ashell-i18n` and
//! `ashell-services`. The standalone validator keeps equivalent local types so
//! `config.rs` stays close to upstream without pulling in GUI dependencies.

use serde::Deserialize;

/// Unit override for temperature indicators.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TemperatureUnit {
    Celsius,
    Fahrenheit,
}

impl TemperatureUnit {
    #[must_use]
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Celsius => "\u{00b0}C",
            Self::Fahrenheit => "\u{00b0}F",
        }
    }

    #[must_use]
    pub fn convert_celsius(self, celsius: i32) -> i32 {
        match self {
            Self::Celsius => celsius,
            Self::Fahrenheit => celsius * 9 / 5 + 32,
        }
    }
}

/// Unit system used for default temperature thresholds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitSystem {
    Metric,
    Imperial,
}

impl UnitSystem {
    #[must_use]
    pub fn temperature_unit(self) -> TemperatureUnit {
        match self {
            Self::Metric => TemperatureUnit::Celsius,
            Self::Imperial => TemperatureUnit::Fahrenheit,
        }
    }
}

/// The validator has no locale database; upstream resolves this from the
/// user's locale. Metric matches the upstream default region.
#[must_use]
pub fn unit_system() -> UnitSystem {
    UnitSystem::Metric
}

/// Peripheral kind used by the settings indicators list.
#[derive(Deserialize, Copy, Clone, Debug, PartialEq, Eq)]
pub enum PeripheralDeviceKind {
    Keyboard,
    Mouse,
    Headphones,
    Gamepad,
}
