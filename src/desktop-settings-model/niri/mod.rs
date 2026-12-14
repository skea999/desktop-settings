//! Niri typed values and lossless KDL reader/applier.

pub mod apply;
pub mod read;
pub mod values;
pub mod wallpaper;

pub use read::NiriConfig;
pub use values::{
    NiriAnimation, NiriBindAction, NiriDebug, NiriEdgeGesture, NiriEnvVar, NiriFloatingPosition,
    NiriGestures, NiriHotCorners, NiriKeybind, NiriLayerRule, NiriOutput, NiriPosition,
    NiriRuleMatch, NiriRuleShadow, NiriRuleShadowOffset, NiriRuleSize, NiriSpawn, NiriStruts,
    NiriSwitchEvents, NiriTabIndicatorRule, NiriTablet, NiriTouch, NiriTrackpoint, NiriValues,
    NiriVrr, NiriWindowRule, NiriWorkspace,
};
