//! Desktop entry discovery.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use desktop_settings_core::applications::{
    discover_from_env_values, discover_in, merge_sources, resolve_data_home, resolve_dirs,
};
use desktop_settings_core::fs::guard::MAX_CONFIG_BYTES;

fn fixture(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("applications")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("applications")).unwrap();
    root
}

fn entry(name: &str, body: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName={name}\n{body}")
}

fn shadow_roots(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let home = fixture(name);
    let system = home.join("system");
    let user_apps = home.join("applications");
    let system_apps = system.join("applications");
    fs::create_dir_all(&system_apps).unwrap();
    (home, system, user_apps, system_apps)
}

fn discovered_ids(home: &Path) -> Vec<String> {
    discover_in(Some(home), &[])
        .into_iter()
        .map(|app| app.id)
        .collect()
}

#[test]
fn discovers_visible_entries_and_filters_hidden_ones() {
    let home = fixture("discover");
    let apps = home.join("applications");
    fs::write(
        apps.join("firefox.desktop"),
        entry("Firefox", "MimeType=text/html;x-scheme-handler/http;\n"),
    )
    .unwrap();
    fs::write(
        apps.join("hidden.desktop"),
        entry("Hidden", "Hidden=true\n"),
    )
    .unwrap();
    fs::write(apps.join("cli.desktop"), entry("CLI", "NoDisplay=true\n")).unwrap();
    fs::create_dir_all(apps.join("sub")).unwrap();
    fs::write(
        apps.join("sub/tool.desktop"),
        entry("Tool", "MimeType=application/pdf;\n"),
    )
    .unwrap();

    let found = discover_in(Some(&home), &[]);

    let ids: Vec<&str> = found.iter().map(|app| app.id.as_str()).collect();
    assert_eq!(ids, vec!["firefox.desktop", "sub-tool.desktop"]);
    assert_eq!(
        found[0].mime_types,
        vec!["text/html", "x-scheme-handler/http"]
    );
    assert_eq!(found[1].name, "Tool");
}

#[test]
fn first_data_dir_wins_for_duplicate_ids() {
    let home = fixture("precedence");
    let system = home.join("system");
    fs::create_dir_all(home.join("applications")).unwrap();
    fs::create_dir_all(system.join("applications")).unwrap();
    fs::write(
        home.join("applications/browser.desktop"),
        entry("User Browser", ""),
    )
    .unwrap();
    fs::write(
        system.join("applications/browser.desktop"),
        entry("System Browser", ""),
    )
    .unwrap();

    let found = discover_in(Some(&home), &[system]);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "User Browser");
}

#[test]
fn hidden_or_unsupported_higher_priority_entries_shadow_lower_priority_ids() {
    let (home, system, user_apps, system_apps) = shadow_roots("shadow");
    for (id, body) in [
        ("hidden.desktop", "Hidden=true\n"),
        ("nodisplay.desktop", "NoDisplay=true\n"),
        ("link.desktop", "Type=Link\n"),
    ] {
        fs::write(user_apps.join(id), entry("User Entry", body)).unwrap();
        fs::write(system_apps.join(id), entry("System Entry", "")).unwrap();
    }
    fs::write(
        system_apps.join("visible.desktop"),
        entry("Visible System", ""),
    )
    .unwrap();

    let found = discover_in(Some(&home), &[system]);

    assert_eq!(
        found.iter().map(|app| app.id.as_str()).collect::<Vec<_>>(),
        vec!["visible.desktop"]
    );
}

#[test]
fn missing_type_entry_is_ignored_and_does_not_shadow_lower_entry() {
    let (home, system, user_apps, system_apps) = shadow_roots("missing-type");
    fs::write(
        user_apps.join("missing.desktop"),
        "[Desktop Entry]\nName=Missing\n",
    )
    .unwrap();
    fs::write(system_apps.join("missing.desktop"), entry("Complete", "")).unwrap();

    let found = discover_in(Some(&home), &[system]);

    assert_eq!(found.len(), 1, "missing Type must not mask the lower entry");
    assert_eq!(found[0].id, "missing.desktop");
    assert_eq!(found[0].name, "Complete");
}

#[cfg(unix)]
#[test]
fn ignores_directory_symlinks_loops_and_outside_targets() {
    use std::os::unix::fs::symlink;

    let home = fixture("symlinks");
    let apps = home.join("applications");
    fs::write(apps.join("visible.desktop"), entry("Visible", "")).unwrap();
    let outside = home.join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("secret.desktop"), entry("Secret", "")).unwrap();
    symlink(&outside, apps.join("outside")).unwrap();
    symlink(&apps, apps.join("loop")).unwrap();

    assert_eq!(discovered_ids(&home), vec!["visible.desktop"]);
}

#[test]
fn ignores_oversized_desktop_entries() {
    let home = fixture("oversized-entry");
    let apps = home.join("applications");
    fs::write(apps.join("small.desktop"), entry("Small", "")).unwrap();
    fs::File::create(apps.join("large.desktop"))
        .unwrap()
        .set_len(MAX_CONFIG_BYTES + 1)
        .unwrap();

    assert_eq!(discovered_ids(&home), vec!["small.desktop"]);
}

#[test]
fn relative_xdg_paths_are_ignored() {
    assert_eq!(
        resolve_data_home(
            Some(OsStr::new("relative/share")),
            Some(Path::new("/home/u"))
        ),
        Some(PathBuf::from("/home/u/.local/share"))
    );
    assert_eq!(
        resolve_data_home(Some(OsStr::new("relative/share")), None),
        None
    );
    assert_eq!(
        resolve_dirs(
            Some(OsStr::new("relative:/opt/share:")),
            &["/usr/local/share", "/usr/share"],
        ),
        vec![PathBuf::from("/opt/share")]
    );
    assert_eq!(
        resolve_dirs(Some(OsStr::new("")), &["/usr/share"]),
        vec![PathBuf::from("/usr/share")]
    );

    let home = fixture("relative-xdg");
    let default_apps = home.join(".local/share/applications");
    fs::create_dir_all(&default_apps).unwrap();
    fs::write(default_apps.join("default.desktop"), entry("Default", "")).unwrap();
    let relative = home.join("relative");
    fs::create_dir_all(relative.join("applications")).unwrap();
    fs::write(
        relative.join("applications/relative.desktop"),
        entry("Relative", ""),
    )
    .unwrap();

    let found = discover_from_env_values(
        Some(&home),
        Some(OsStr::new("relative")),
        Some(OsStr::new("relative")),
    );

    assert_eq!(
        found.iter().map(|app| app.id.as_str()).collect::<Vec<_>>(),
        vec!["default.desktop"]
    );
}

#[test]
fn mimeapps_sources_are_bounded_and_regular_files_only() {
    let root = fixture("mimeapps-bounds");
    let oversized = root.join("oversized.list");
    fs::File::create(&oversized)
        .unwrap()
        .set_len(MAX_CONFIG_BYTES + 1)
        .unwrap();
    let directory = root.join("directory.list");
    fs::create_dir(&directory).unwrap();
    let valid = root.join("valid.list");
    fs::write(&valid, "[Default Applications]\ntext/html=valid.desktop\n").unwrap();

    let values = merge_sources(&[oversized, directory, valid]);

    assert_eq!(
        values.defaults.get("text/html").unwrap(),
        &["valid.desktop"]
    );
    assert_eq!(values.defaults.len(), 1);
}

#[test]
fn merges_user_and_system_mimeapps_with_user_first() {
    let root = fixture("merge");
    let user = root.join("user-mimeapps.list");
    let system = root.join("system-mimeapps.list");
    fs::write(&user, "[Default Applications]\ntext/html=user.desktop\n").unwrap();
    fs::write(
        &system,
        "[Default Applications]\ntext/html=system.desktop\napplication/pdf=zathura.desktop\n",
    )
    .unwrap();

    let values = desktop_settings_core::applications::merge_sources(&[user, system]);

    assert_eq!(values.defaults.get("text/html").unwrap(), &["user.desktop"]);
    assert_eq!(
        values.defaults.get("application/pdf").unwrap(),
        &["zathura.desktop"]
    );
}
