//! Wallpaper startup-command detection inside Niri `spawn-at-startup`.

use std::path::Path;

use super::values::{NiriSpawn, NiriValues};

const IMAGE_EXTENSIONS: [&str; 9] = [
    "jpg", "jpeg", "png", "webp", "gif", "bmp", "jxl", "tif", "tiff",
];

const VALUE_OPTIONS: [&str; 12] = [
    "--resize",
    "--crop-gravity",
    "--fill-color",
    "--filter",
    "--transition-type",
    "--transition-duration",
    "--transition-fps",
    "--transition-step",
    "--transition-angle",
    "--transition-pos",
    "--transition-bezier",
    "--outputs",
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

fn option_takes_value(token: &str) -> bool {
    VALUE_OPTIONS.contains(&token)
}

fn image_position(command: &[String]) -> Option<usize> {
    let mut index = 2;
    let mut extension_candidate = None;
    let mut non_option_candidate = None;
    while index < command.len() {
        let token = &command[index];
        if token == "--" {
            return (index + 1 < command.len()).then_some(index + 1);
        }
        if token.starts_with('-') {
            if !token.contains('=') && option_takes_value(token) {
                index += 2;
            } else {
                index += 1;
            }
            continue;
        }
        if Path::new(token)
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                IMAGE_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
            })
        {
            extension_candidate = Some(index);
        }
        non_option_candidate = Some(index);
        index += 1;
    }
    extension_candidate.or(non_option_candidate)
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

fn rebuild_command(command: &[String], image: &str, resize: &str) -> Vec<String> {
    let image_position = image_position(command);
    let mut rebuilt = Vec::with_capacity(command.len() + 3);
    rebuilt.push(
        command
            .first()
            .cloned()
            .unwrap_or_else(|| "awww".to_owned()),
    );
    rebuilt.push("img".to_owned());
    rebuilt.push("--resize".to_owned());
    rebuilt.push(resize.to_owned());
    let mut inserted = false;
    let mut index = 2;
    while index < command.len() {
        let token = &command[index];
        if token == "--resize" {
            index += 1;
            if index < command.len() && !command[index].starts_with('-') {
                index += 1;
            }
            continue;
        }
        if token.starts_with("--resize=") {
            index += 1;
            continue;
        }
        if Some(index) == image_position {
            rebuilt.push(image.to_owned());
            inserted = true;
            index += 1;
            continue;
        }
        rebuilt.push(token.clone());
        index += 1;
    }
    if !inserted {
        rebuilt.push(image.to_owned());
    }
    rebuilt
}

/// Replace the wallpaper argument and resize mode, or add the startup entries
/// when missing.
pub fn set_image(values: &mut NiriValues, image: &str, resize: &str) -> bool {
    let mut found = false;
    let mut changed = false;
    for spawn in values
        .spawn_at_startup
        .iter_mut()
        .filter(|spawn| is_wallpaper(&spawn.command))
    {
        found = true;
        let rebuilt = rebuild_command(&spawn.command, image, resize);
        if spawn.command != rebuilt {
            spawn.command = rebuilt;
            changed = true;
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
        command: vec![
            "awww".to_owned(),
            "img".to_owned(),
            "--resize".to_owned(),
            resize.to_owned(),
            image.to_owned(),
        ],
    });
    true
}
