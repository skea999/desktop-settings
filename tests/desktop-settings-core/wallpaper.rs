//! Wallpaper command safety: canonical image paths and `--` option guard.

use std::fs;
use std::path::{Path, PathBuf};

use desktop_settings_core::wallpaper::{self, ResizeMode};

#[path = "../support/temp.rs"]
mod temp;

#[cfg(unix)]
fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("set executable");
}

#[cfg(unix)]
fn assert_mode(path: &Path, expected: u32) {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(path)
        .expect("stat mode target")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, expected, "unexpected mode on {}", path.display());
}

#[cfg(unix)]
fn marker_fixture(name: &str, marker_mode: u32) -> (PathBuf, PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let home = temp::case_dir("wallpaper", name);
    let wayle = home.join(".config/wayle");
    fs::create_dir_all(&wayle).expect("create wayle dir");
    let marker = home.join(wallpaper::SEED_MARKER_RELATIVE);
    fs::write(&marker, b"keep").expect("write marker");
    fs::set_permissions(&marker, fs::Permissions::from_mode(marker_mode)).expect("chmod marker");
    (home, wayle, marker)
}

#[test]
fn resolve_image_returns_a_canonical_regular_file() {
    let directory = temp::case_dir("wallpaper", "resolve");
    let image = directory.join("wall.png");
    fs::write(&image, b"png").expect("write image");

    let resolved = wallpaper::resolve_image(&image).expect("resolve image");
    assert_eq!(resolved, fs::canonicalize(&image).expect("canonical"));
    assert!(resolved.is_absolute());

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        let link = directory.join("link.png");
        symlink(&image, &link).expect("create symlink");
        assert_eq!(
            wallpaper::resolve_image(&link).expect("resolve link"),
            resolved
        );
    }

    let folder = directory.join("folder");
    fs::create_dir(&folder).expect("create folder");
    let error = wallpaper::resolve_image(&folder).expect_err("directory must fail");
    assert!(error.contains("not a regular file"), "{error}");

    let missing = directory.join("missing.png");
    let error = wallpaper::resolve_image(&missing).expect_err("missing image must fail");
    assert!(error.contains("cannot resolve image"), "{error}");
}

#[cfg(unix)]
#[test]
fn set_passes_double_dash_and_the_canonical_path() {
    let directory = temp::case_dir("wallpaper", "set");
    let image = directory.join("-wall.png");
    fs::write(&image, b"png").expect("write image");
    let log = directory.join("argv.log");
    let fake = directory.join("fake-awww");
    fs::write(
        &fake,
        format!(
            "#!/bin/sh\n[ \"$#\" -eq 5 ] || exit 2\n[ \"$1\" = img ] || exit 2\n[ \"$2\" = --resize ] || exit 2\n[ \"$3\" = fit ] || exit 2\n[ \"$4\" = -- ] || exit 2\ncase \"$5\" in /*) ;; *) exit 2;; esac\nprintf '%s\\n' \"$1\" \"$2\" \"$3\" \"$4\" \"$5\" > '{}'\n",
            log.display()
        ),
    )
    .expect("write fake awww");
    executable(&fake);

    wallpaper::set(&fake, &image, ResizeMode::Fit).expect("set wallpaper");

    let logged = fs::read_to_string(&log).expect("read log");
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(lines.len(), 5, "{logged}");
    assert_eq!(lines[0], "img");
    assert_eq!(lines[1], "--resize");
    assert_eq!(lines[2], "fit");
    assert_eq!(lines[3], "--");
    assert_eq!(
        PathBuf::from(lines[4]),
        fs::canonicalize(&image).expect("canonical")
    );
}

#[test]
fn ensure_seed_marker_creates_parent_and_empty_marker() {
    let home = temp::case_dir("wallpaper", "marker");
    let marker = wallpaper::ensure_seed_marker(&home).expect("create seed marker");

    assert_eq!(marker, home.join(wallpaper::SEED_MARKER_RELATIVE));
    assert!(marker.is_file());
    assert_eq!(fs::read(&marker).expect("read marker"), b"");
    for bad in [
        Path::new("/"),
        Path::new("/./"),
        Path::new("/./tmp"),
        Path::new("/tmp/.."),
    ] {
        assert!(
            wallpaper::ensure_seed_marker(bad).is_err(),
            "degenerate home must be rejected: {}",
            bad.display()
        );
    }
    let relative = wallpaper::ensure_seed_marker(Path::new("relative-home"));
    assert!(relative.is_err(), "relative home must be rejected");

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        for dir in [home.join(".config"), home.join(".config/wayle")] {
            assert_mode(&dir, 0o700);
        }
        assert_mode(&marker, 0o600);

        let linked = temp::case_dir("wallpaper", "marker-symlink");
        let target = linked.join("target");
        fs::create_dir_all(&target).expect("create symlink target");
        fs::create_dir_all(linked.join(".config")).expect("create config dir");
        symlink(&target, linked.join(".config/wayle")).expect("create wayle symlink");
        let error = wallpaper::ensure_seed_marker(&linked).expect_err("symlink must fail");
        assert!(error.contains("symlinked"), "{error}");

        let swapped = temp::case_dir("wallpaper", "marker-file-symlink");
        fs::create_dir_all(swapped.join(".config/wayle")).expect("create wayle dir");
        let outside = swapped.join("outside");
        fs::write(&outside, b"keep").expect("write outside target");
        symlink(&outside, swapped.join(wallpaper::SEED_MARKER_RELATIVE))
            .expect("create marker symlink");
        let error = wallpaper::ensure_seed_marker(&swapped).expect_err("marker symlink must fail");
        assert!(error.contains("symlinked"), "{error}");
        assert_eq!(fs::read(&outside).expect("read outside"), b"keep");
    }
}

#[cfg(unix)]
#[test]
fn ensure_seed_marker_rejects_fifo_without_blocking() {
    use std::os::unix::fs::FileTypeExt;

    let home = temp::case_dir("wallpaper", "marker-fifo");
    fs::create_dir_all(home.join(".config/wayle")).expect("create wayle dir");
    let marker = home.join(wallpaper::SEED_MARKER_RELATIVE);
    let status = std::process::Command::new("mkfifo")
        .arg(&marker)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo must succeed");

    let start = std::time::Instant::now();
    let error = wallpaper::ensure_seed_marker(&home).expect_err("FIFO marker must fail");

    assert!(error.contains("not a regular file"), "{error}");
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
    assert!(
        fs::symlink_metadata(&marker)
            .expect("marker metadata")
            .file_type()
            .is_fifo()
    );
}

#[cfg(unix)]
#[test]
fn ensure_seed_marker_enforces_existing_dir_and_marker_modes() {
    use std::os::unix::fs::PermissionsExt;

    let (home, wayle, marker) = marker_fixture("existing-marker-mode", 0o666);
    fs::set_permissions(&wayle, fs::Permissions::from_mode(0o755)).expect("chmod wayle");

    let created = wallpaper::ensure_seed_marker(&home).expect("enforce existing marker modes");

    assert_eq!(created, marker);
    assert_eq!(fs::read(&marker).expect("read marker"), b"keep");
    for dir in [home.join(".config"), wayle] {
        assert_mode(&dir, 0o700);
    }
    assert_mode(&marker, 0o600);

    let writable = temp::case_dir("wallpaper", "writable-wayle");
    fs::create_dir_all(writable.join(".config/wayle")).expect("create writable wayle");
    fs::set_permissions(
        writable.join(".config/wayle"),
        fs::Permissions::from_mode(0o777),
    )
    .expect("chmod writable wayle");
    let error = wallpaper::ensure_seed_marker(&writable).expect_err("writable dir rejected");
    assert!(error.contains("writable"), "{error}");

    let writable_config = temp::case_dir("wallpaper", "writable-config");
    fs::create_dir_all(writable_config.join(".config/wayle")).expect("create config dir");
    fs::set_permissions(
        writable_config.join(".config"),
        fs::Permissions::from_mode(0o770),
    )
    .expect("chmod writable config");
    let error =
        wallpaper::ensure_seed_marker(&writable_config).expect_err("writable config rejected");
    assert!(error.contains("writable"), "{error}");
}

#[cfg(unix)]
#[test]
fn ensure_seed_marker_repairs_read_only_marker_preserving_content() {
    for mode in [0o400, 0o444] {
        let (home, _wayle, marker) = marker_fixture(&format!("readonly-marker-{mode:o}"), mode);

        let created = wallpaper::ensure_seed_marker(&home).expect("repair read-only marker");

        assert_eq!(created, marker);
        assert_eq!(fs::read(&marker).expect("read marker"), b"keep");
        assert_mode(&marker, 0o600);
    }
}

#[cfg(unix)]
#[test]
fn ensure_seed_marker_rejects_paths_not_owned_by_current_user() {
    let euid = rustix::process::geteuid().as_raw();
    let foreign = euid.wrapping_add(1);

    let dir_home = temp::case_dir("wallpaper", "foreign-owner-dir");
    fs::create_dir(dir_home.join(".config")).expect("create existing config dir");
    let error = wallpaper::ensure_seed_marker_for_uid(&dir_home, foreign)
        .expect_err("directory not owned by expected user must fail");
    assert!(
        error.contains("wallpaper path") && error.contains("must be owned by the current user"),
        "{error}"
    );

    let marker_home = temp::case_dir("wallpaper", "foreign-owner-marker");
    let error = wallpaper::ensure_seed_marker_for_uid(&marker_home, foreign)
        .expect_err("marker not owned by expected user must fail");
    assert!(
        error.contains("wallpaper marker") && error.contains("must be owned by the current user"),
        "{error}"
    );
}

#[test]
fn validate_home_path_rejects_root_and_non_normal_components() {
    use desktop_settings_core::paths::validate_home_path;
    let home = temp::case_dir("wallpaper", "home-validation");
    assert!(validate_home_path(&home).is_ok());
    for bad in [
        Path::new("relative"),
        Path::new("/"),
        Path::new("/./"),
        Path::new("/./tmp"),
        Path::new("/tmp/.."),
        Path::new("/tmp/foo/.."),
    ] {
        assert!(
            validate_home_path(bad).is_err(),
            "expected rejection for {}",
            bad.display()
        );
    }
}

#[cfg(unix)]
#[test]
fn set_timeout_kills_slow_fake_awww_promptly() {
    use std::time::{Duration, Instant};

    let directory = temp::case_dir("wallpaper", "timeout");
    let image = directory.join("wall.png");
    fs::write(&image, b"png").expect("write image");
    let fake = directory.join("fake-awww");
    fs::write(&fake, b"#!/bin/sh\nsleep 30\n").expect("write fake awww");
    executable(&fake);
    let start = Instant::now();

    let error =
        wallpaper::set_with_timeout(&fake, &image, ResizeMode::Crop, Duration::from_millis(100))
            .expect_err("slow awww must time out");

    assert!(error.contains("timed out"), "{error}");
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "awww timeout took {:?}",
        start.elapsed()
    );
}

#[test]
fn resize_modes_match_upstream_values_and_default_to_crop() {
    assert_eq!(ResizeMode::default(), ResizeMode::Crop);
    for (mode, text) in [
        (ResizeMode::No, "no"),
        (ResizeMode::Crop, "crop"),
        (ResizeMode::Fit, "fit"),
        (ResizeMode::Stretch, "stretch"),
    ] {
        assert_eq!(mode.as_str(), text);
        assert_eq!(ResizeMode::parse(text), Some(mode));
        assert_eq!(mode.to_string(), text);
    }
    assert_eq!(ResizeMode::parse("shrink"), None);
    for mode in ResizeMode::ALL {
        assert!(ResizeMode::parse(mode.as_str()).is_some());
    }
    assert_eq!(ResizeMode::ALL.len(), 4);
}
