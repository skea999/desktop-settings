//! Wallpaper startup-command detection.

use desktop_settings_model::niri::NiriValues;
use desktop_settings_model::niri::values::NiriSpawn;
use desktop_settings_model::niri::wallpaper::{has_entries, image, remove_entries, set_image};

fn spawn(tokens: &[&str]) -> NiriSpawn {
    NiriSpawn {
        command: tokens.iter().map(|token| (*token).to_owned()).collect(),
    }
}

#[test]
fn finds_the_image_in_awww_and_swww_entries() {
    let mut values = NiriValues {
        spawn_at_startup: vec![
            spawn(&["awww-daemon"]),
            spawn(&["awww", "img", "/old/wall.jpg", "--transition-type", "wipe"]),
        ],
        ..NiriValues::default()
    };
    assert_eq!(image(&values).as_deref(), Some("/old/wall.jpg"));

    assert!(set_image(&mut values, "/new/wall.png", "crop"));
    assert_eq!(image(&values).as_deref(), Some("/new/wall.png"));

    let legacy = NiriValues {
        spawn_at_startup: vec![spawn(&["swww", "img", "/legacy.jpeg"])],
        ..NiriValues::default()
    };
    assert_eq!(image(&legacy).as_deref(), Some("/legacy.jpeg"));
}

#[test]
fn rewrites_every_wallpaper_entry_and_reads_the_last() {
    let mut values = NiriValues {
        spawn_at_startup: vec![
            spawn(&["awww", "img", "/old-one.jpg"]),
            spawn(&["swww", "img", "/old-two.png"]),
        ],
        ..NiriValues::default()
    };
    assert_eq!(image(&values).as_deref(), Some("/old-two.png"));

    assert!(set_image(&mut values, "/new.jpg", "crop"));

    assert_eq!(
        values.spawn_at_startup[0].command,
        vec!["awww", "img", "--resize", "crop", "/new.jpg"]
    );
    assert_eq!(
        values.spawn_at_startup[1].command,
        vec!["swww", "img", "--resize", "crop", "/new.jpg"]
    );
    assert_eq!(image(&values).as_deref(), Some("/new.jpg"));
    assert!(!set_image(&mut values, "/new.jpg", "crop"));
}

#[test]
fn adds_daemon_and_image_entries_when_missing() {
    let mut values = NiriValues::default();

    assert!(set_image(&mut values, "/new/wall.jpg", "crop"));

    assert_eq!(values.spawn_at_startup[0].command, vec!["awww-daemon"]);
    assert_eq!(
        values.spawn_at_startup[1].command,
        vec!["awww", "img", "--resize", "crop", "/new/wall.jpg"]
    );
    assert!(!set_image(&mut values, "/new/wall.jpg", "crop"));
}

#[test]
fn keeps_an_existing_daemon_entry() {
    let mut values = NiriValues {
        spawn_at_startup: vec![spawn(&["awww-daemon"])],
        ..NiriValues::default()
    };

    set_image(&mut values, "/new/wall.jpg", "crop");

    assert_eq!(values.spawn_at_startup.len(), 2);
    assert_eq!(values.spawn_at_startup[0].command, vec!["awww-daemon"]);
}

#[test]
fn removes_wallpaper_and_daemon_entries_only() {
    let mut values = NiriValues {
        spawn_at_startup: vec![
            spawn(&["awww-daemon"]),
            spawn(&["awww", "img", "/wall.jpg"]),
            spawn(&["swww", "img", "/legacy.jpg"]),
            spawn(&["swww-daemon"]),
            spawn(&["foot", "--server"]),
        ],
        ..NiriValues::default()
    };
    assert!(has_entries(&values));

    assert!(remove_entries(&mut values));

    assert_eq!(values.spawn_at_startup.len(), 1);
    assert_eq!(values.spawn_at_startup[0].command, vec!["foot", "--server"]);
    assert!(!has_entries(&values));
    assert!(!remove_entries(&mut values));
}

#[test]
fn malformed_awww_entries_keep_img_and_append_the_missing_path() {
    let mut bare = NiriValues {
        spawn_at_startup: vec![spawn(&["awww", "img"])],
        ..NiriValues::default()
    };
    assert_eq!(image(&bare), None);
    assert!(set_image(&mut bare, "/new/wall.png", "crop"));
    assert_eq!(
        bare.spawn_at_startup[0].command,
        vec!["awww", "img", "--resize", "crop", "/new/wall.png"]
    );
    assert_eq!(image(&bare).as_deref(), Some("/new/wall.png"));
    assert!(!set_image(&mut bare, "/new/wall.png", "crop"));

    let mut separator = NiriValues {
        spawn_at_startup: vec![spawn(&["awww", "img", "--"])],
        ..NiriValues::default()
    };
    assert!(set_image(&mut separator, "/new/wall.png", "crop"));
    assert_eq!(
        separator.spawn_at_startup[0].command,
        vec!["awww", "img", "--resize", "crop", "--", "/new/wall.png"]
    );

    let mut flags = NiriValues {
        spawn_at_startup: vec![spawn(&["awww", "img", "--transition-type", "wipe"])],
        ..NiriValues::default()
    };
    assert_eq!(image(&flags), None);
    assert!(set_image(&mut flags, "/new/wall.png", "crop"));
    assert_eq!(
        flags.spawn_at_startup[0].command,
        vec![
            "awww",
            "img",
            "--resize",
            "crop",
            "--transition-type",
            "wipe",
            "/new/wall.png"
        ]
    );

    let mut path_without_extension = NiriValues {
        spawn_at_startup: vec![spawn(&["awww", "img", "/old/wall"])],
        ..NiriValues::default()
    };
    assert!(set_image(&mut path_without_extension, "/new/wall", "crop"));
    assert_eq!(
        path_without_extension.spawn_at_startup[0].command,
        vec!["awww", "img", "--resize", "crop", "/new/wall"]
    );
}

#[test]
fn updates_resize_mode_and_preserves_other_flags_and_separator() {
    let mut values = NiriValues {
        spawn_at_startup: vec![
            spawn(&[
                "awww",
                "img",
                "--transition-type",
                "wipe",
                "--resize",
                "fit",
                "/old.jpg",
            ]),
            spawn(&["swww", "img", "--resize=stretch", "--", "/legacy.jpg"]),
        ],
        ..NiriValues::default()
    };

    assert!(set_image(&mut values, "/new.png", "stretch"));
    assert_eq!(
        values.spawn_at_startup[0].command,
        vec![
            "awww",
            "img",
            "--resize",
            "stretch",
            "--transition-type",
            "wipe",
            "/new.png"
        ]
    );
    assert_eq!(
        values.spawn_at_startup[1].command,
        vec!["swww", "img", "--resize", "stretch", "--", "/new.png"]
    );
    assert_eq!(image(&values).as_deref(), Some("/new.png"));
    assert!(!set_image(&mut values, "/new.png", "stretch"));
    assert!(set_image(&mut values, "/new.png", "no"));
    assert!(
        values.spawn_at_startup[0]
            .command
            .windows(2)
            .any(|pair| pair[0] == "--resize" && pair[1] == "no")
    );
}

#[test]
fn reads_image_with_other_flags_present() {
    let values = NiriValues {
        spawn_at_startup: vec![
            spawn(&[
                "awww",
                "img",
                "--resize",
                "fit",
                "--transition-type",
                "wipe",
                "/wall.png",
            ]),
            spawn(&["awww", "img", "--no-resize", "/bare-path"]),
        ],
        ..NiriValues::default()
    };
    assert_eq!(image(&values).as_deref(), Some("/bare-path"));
}
