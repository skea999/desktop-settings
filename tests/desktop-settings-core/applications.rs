//! Desktop entry discovery.

use std::fs;
use std::path::PathBuf;

use desktop_settings_core::applications::discover_in;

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
