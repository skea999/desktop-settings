//! Shared control-character cases for integration tests.

/// Control and line-separator strings rejected by RUNE and YAML renderers.
pub const DISALLOWED: [&str; 6] = [
    "nul\0",
    "esc\u{1b}",
    "del\u{7f}",
    "c1\u{85}",
    "line\u{2028}",
    "para\u{2029}",
];
