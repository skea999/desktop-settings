//! Wallpaper startup-command detection inside Niri `spawn-at-startup`.

use std::path::Path;

use super::values::{NiriSpawn, NiriValues};

const IMAGE_EXTENSIONS: [&str; 9] = [
    "jpg", "jpeg", "png", "webp", "gif", "bmp", "jxl", "tif", "tiff",
];

fn program(command: &[String]) -> &str {
    command
        .first()
        .and_then(|token| Path::new(token).file_name())
        .and_then(|name| name.to_str())
        .unwrap_or_default()
}

fn is_wallpaper(command: &[String]) -> bool {
    matches!(program(command), "awww" | "swww") && command.get(1).is_some_and(|arg| arg == "img")
}

fn is_daemon(command: &[String]) -> bool {
    matches!(program(command), "awww-daemon" | "swww-daemon")
}

fn image_position(command: &[String]) -> Option<usize> {
    command
        .iter()
        .enumerate()
        .skip(2)
        .rev()
        .find_map(|(index, token)| {
            Path::new(token)
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    IMAGE_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
                })
                .then_some(index)
        })
        .or_else(|| {
            let last = command.last()?;
            let previous = command.get(command.len().checked_sub(2)?)?;
            let option_takes_value = previous.starts_with('-') && previous.as_str() != "--";
            (command.len() > 2 && !last.starts_with('-') && !option_takes_value)
                .then(|| command.len() - 1)
        })
}

/// Current wallpaper path from the last matching startup entry.
///
/// Startup entries run in order, so the last `awww img` wins.
#[must_use]
pub fn image(values: &NiriValues) -> Option<String> {
    values
        .spawn_at_startup
        .iter()
        .rev()
        .filter(|spawn| is_wallpaper(&spawn.command))
        .find_map(|spawn| {
            let position = image_position(&spawn.command)?;
            Some(spawn.command[position].clone())
        })
}

/// Whether a wallpaper or daemon startup entry exists.
#[must_use]
pub fn has_entries(values: &NiriValues) -> bool {
    values
        .spawn_at_startup
        .iter()
        .any(|spawn| is_wallpaper(&spawn.command) || is_daemon(&spawn.command))
}

/// Remove every wallpaper and daemon startup entry.
///
/// Legacy `swww` entries are removed too, because the picker rewrites them.
pub fn remove_entries(values: &mut NiriValues) -> bool {
    let before = values.spawn_at_startup.len();
    values
        .spawn_at_startup
        .retain(|spawn| !is_wallpaper(&spawn.command) && !is_daemon(&spawn.command));
    values.spawn_at_startup.len() != before
}

/// Replace the wallpaper argument, or add the startup entries when missing.
pub fn set_image(values: &mut NiriValues, image: &str) -> bool {
    let mut found = false;
    let mut changed = false;
    for spawn in values
        .spawn_at_startup
        .iter_mut()
        .filter(|spawn| is_wallpaper(&spawn.command))
    {
        found = true;
        match image_position(&spawn.command) {
            Some(position) => {
                if spawn.command[position] != image {
                    spawn.command[position] = image.to_owned();
                    changed = true;
                }
            }
            None => {
                spawn.command.push(image.to_owned());
                changed = true;
            }
        }
    }
    if found {
        return changed;
    }

    if !values
        .spawn_at_startup
        .iter()
        .any(|spawn| is_daemon(&spawn.command))
    {
        values.spawn_at_startup.push(NiriSpawn {
            command: vec!["awww-daemon".to_owned()],
        });
    }
    values.spawn_at_startup.push(NiriSpawn {
        command: vec!["awww".to_owned(), "img".to_owned(), image.to_owned()],
    });
    true
}
