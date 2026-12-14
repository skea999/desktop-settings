//! Niri typed values and lossless KDL reader/applier.

pub mod apply;
pub mod read;
pub mod values;
pub mod wallpaper;

pub use read::NiriConfig;
pub use values::{
    NiriBindAction, NiriEdgeGesture, NiriEnvVar, NiriFloatingPosition, NiriGestures, NiriKeybind,
    NiriLayerRule, NiriOutput, NiriPosition, NiriRuleMatch, NiriRuleShadow, NiriRuleShadowOffset,
    NiriRuleSize, NiriSpawn, NiriStruts, NiriTabIndicatorRule, NiriValues, NiriVrr, NiriWindowRule,
    NiriWorkspace,
};
