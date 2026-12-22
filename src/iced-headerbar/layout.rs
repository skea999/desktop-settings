//! Window button layout tokens shared with GTK decoration configuration.

/// One standard titlebar/window button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowButton {
    Minimize,
    Maximize,
    Close,
}

/// Parsed `gtk-decoration-layout` (standard GNOME/GTK/XDG layout syntax).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowButtonLayout {
    pub left: Vec<WindowButton>,
    pub right: Vec<WindowButton>,
}

impl Default for WindowButtonLayout {
    fn default() -> Self {
        Self {
            left: Vec::new(),
            right: vec![
                WindowButton::Minimize,
                WindowButton::Maximize,
                WindowButton::Close,
            ],
        }
    }
}

impl WindowButtonLayout {
    /// Parse a standard `left:right` decoration layout string.
    ///
    /// Unknown tokens (for example `menu` or `icon`) are ignored. Each
    /// recognized button appears at most once across both sides, keeping its
    /// first occurrence, so the result holds at most three buttons. Returns
    /// `None` when no recognized button remains or the separator is invalid.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let trimmed = value.trim().trim_matches('"');
        if trimmed.is_empty() {
            return None;
        }
        let (left_text, right_text) = match trimmed.split_once(':') {
            Some((left, right)) => {
                if left.contains(':') || right.contains(':') {
                    return None;
                }
                (left, right)
            }
            None => ("", trimmed),
        };
        let mut seen = [false; 3];
        let left = parse_layout_buttons(left_text, &mut seen);
        let right = if seen.iter().all(|seen| *seen) {
            Vec::new()
        } else {
            parse_layout_buttons(right_text, &mut seen)
        };
        let layout = Self { left, right };
        if layout.left.is_empty() && layout.right.is_empty() {
            None
        } else {
            Some(layout)
        }
    }

    /// Whether a button appears on either side.
    #[must_use]
    pub fn contains(&self, button: WindowButton) -> bool {
        self.left.contains(&button) || self.right.contains(&button)
    }
}

fn parse_layout_buttons(text: &str, seen: &mut [bool; 3]) -> Vec<WindowButton> {
    let mut buttons = Vec::new();
    for token in text.split(',') {
        if seen.iter().all(|seen| *seen) {
            break;
        }
        let (button, index) = match token.trim() {
            "minimize" => (WindowButton::Minimize, 0),
            "maximize" => (WindowButton::Maximize, 1),
            "close" => (WindowButton::Close, 2),
            _ => continue,
        };
        if !seen[index] {
            seen[index] = true;
            buttons.push(button);
        }
    }
    buttons
}
