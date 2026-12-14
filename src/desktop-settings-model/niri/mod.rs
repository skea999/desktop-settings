//! Niri typed values and lossless KDL reader/applier.

pub mod apply;
pub mod read;
pub mod values;
pub mod wallpaper;

pub use read::NiriConfig;
pub use values::{
    NiriBindAction, NiriEdgeGesture, NiriEnvVar, NiriGestures, NiriKeybind, NiriLayerRule,
    NiriOutput, NiriPosition, NiriRuleSize, NiriSpawn, NiriStruts, NiriValues, NiriVrr,
    NiriWindowRule, NiriWorkspace,
};
