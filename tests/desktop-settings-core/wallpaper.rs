//! Wallpaper command safety: canonical image paths and `--` option guard.

use std::fs;
use std::path::{Path, PathBuf};

use desktop_settings_core::wallpaper;

#[path = "../support/temp.rs"]
mod temp;

#[cfg(unix)]
fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("set executable");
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
            "#!/bin/sh\n[ \"$#\" -eq 3 ] || exit 2\n[ \"$1\" = img ] || exit 2\n[ \"$2\" = -- ] || exit 2\ncase \"$3\" in /*) ;; *) exit 2;; esac\nprintf '%s\\n' \"$1\" \"$2\" \"$3\" > '{}'\n",
            log.display()
        ),
    )
    .expect("write fake awww");
    executable(&fake);

    wallpaper::set(&fake, &image).expect("set wallpaper");

    let logged = fs::read_to_string(&log).expect("read log");
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(lines.len(), 3, "{logged}");
    assert_eq!(lines[0], "img");
    assert_eq!(lines[1], "--");
    assert_eq!(
        PathBuf::from(lines[2]),
        fs::canonicalize(&image).expect("canonical")
    );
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

    let error = wallpaper::set_with_timeout(&fake, &image, Duration::from_millis(100))
        .expect_err("slow awww must time out");

    assert!(error.contains("timed out"), "{error}");
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "awww timeout took {:?}",
        start.elapsed()
    );
}
