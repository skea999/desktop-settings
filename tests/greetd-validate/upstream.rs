// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) Kenny Levinsen and contributors
// Copyright (C) 2026 skea999
//
// Ported from greetd `greetd/src/config/mod.rs` and `inish/src/lib.rs` tests
// at pinned tag `0.10.3` (commit
// 08efe60feceea8c81f9571c666880ff1e1c2e3ff); adapted to the public validator API.

//! Upstream greetd config and inish parser tests.

use greetd_validate::config::{
    ConfigFile, ConfigGeneral, ConfigSession, ConfigTerminal, VtSelection, parse_config,
};
use greetd_validate::inish::parse;

fn sess(c: &str, u: &str, s: &str) -> ConfigSession {
    ConfigSession {
        command: c.to_string(),
        user: u.to_string(),
        service: s.to_string(),
    }
}

fn base(vt: VtSelection, general: ConfigGeneral, init: Option<ConfigSession>) -> ConfigFile {
    ConfigFile {
        terminal: ConfigTerminal { vt, switch: true },
        default_session: sess("agreety", "greeter", "greetd-greeter"),
        general,
        initial_session: init,
    }
}

#[test]
fn minimal_config() {
    let config = parse_config(
        "
[terminal]
vt = 1
[default_session]
command = \"agreety\"
",
    )
    .expect("config didn't parse");
    assert_eq!(
        config,
        base(VtSelection::Specific(1), Default::default(), None)
    );
}

#[test]
fn initial_session() {
    let config = parse_config(
        "
[terminal]\nvt = 1\n[default_session]\ncommand = \"agreety\"
[initial_session]
command = \"sway\"
user = \"john\"
",
    )
    .expect("config didn't parse");
    assert_eq!(
        config,
        base(
            VtSelection::Specific(1),
            Default::default(),
            Some(sess("sway", "john", "greetd"))
        )
    );
}

#[test]
fn general() {
    let config = parse_config(
        "
[terminal]\nvt = 1\n[default_session]\ncommand = \"agreety\"
[general]
source_profile = false
runfile = \"/path/to/greetd.state\"
",
    )
    .expect("config didn't parse");
    assert_eq!(
        config,
        base(
            VtSelection::Specific(1),
            ConfigGeneral {
                source_profile: false,
                runfile: "/path/to/greetd.state".to_string(),
                service: "greetd".to_string(),
            },
            None,
        )
    );
}

#[test]
fn invalid_general() {
    assert!(
        parse_config(
            "
[terminal]\nvt = 1\n[default_session]\ncommand = \"agreety\"
[general]
source_profile = maybe
",
        )
        .is_err()
    )
}

#[test]
fn terminal() {
    let config = parse_config(
        "
[default_session]\ncommand = \"agreety\"
[terminal]
vt = 1
",
    )
    .expect("config didn't parse");
    assert_eq!(
        config,
        base(VtSelection::Specific(1), Default::default(), None)
    );
    let config = parse_config(
        "
[default_session]\ncommand = \"agreety\"
[terminal]
vt = next
",
    )
    .expect("config didn't parse");
    assert_eq!(config, base(VtSelection::Next, Default::default(), None));
    let config = parse_config(
        "
[default_session]\ncommand = \"agreety\"
[terminal]
vt = current
",
    )
    .expect("config didn't parse");
    assert_eq!(config, base(VtSelection::Current, Default::default(), None));
}

#[test]
fn invalid_initial_session() {
    assert!(
        parse_config(
            "
[terminal]\nvt = 1\n[default_session]\ncommand = \"agreety\"
[initial_session]
"
        )
        .is_err()
    );
    assert!(
        parse_config(
            "
[terminal]\nvt = 1\n[default_session]\ncommand = \"agreety\"
[initial_session]
command = \"sway\"
"
        )
        .is_err()
    );
    assert!(
        parse_config(
            "
[terminal]\nvt = 1\n[default_session]\ncommand = \"agreety\"
[initial_session]
user = \"user\"
"
        )
        .is_err()
    );
}

#[test]
fn invalid_default_session() {
    assert!(
        parse_config(
            "
[terminal]\nvt = 1
[default_session]
"
        )
        .is_err()
    );
    assert!(
        parse_config(
            "
[terminal]\nvt = 1
[default_session]
user = \"john\"
"
        )
        .is_err()
    );
}

#[test]
fn sections() {
    let config = parse(
        "
[section_a]
[section_b]
",
    )
    .expect("config didn't parse");

    if !config.contains_key("section_a") {
        panic!("named section did not exist");
    }

    if !config.contains_key("section_b") {
        panic!("named section did not exist");
    }

    if !config.contains_key("") {
        panic!("unnamed section did not exist");
    }
}

#[test]
fn fields() {
    let config = parse(
        "
field_outside = 'hello'
[section_a]
field_a = 1234
",
    )
    .expect("config didn't parse");

    let section_a = match config.get("section_a") {
        Some(v) => v,
        None => panic!("named section did not exist"),
    };

    assert_eq!(section_a.get("field_a"), Some(&"1234"));

    let section_unnamed = match config.get("") {
        Some(v) => v,
        None => panic!("unnamed section did not exist"),
    };

    assert_eq!(section_unnamed.get("field_outside"), Some(&"'hello'"));
}

#[test]
fn whitespaces() {
    let config = parse(concat!(
        "\n\n field outside  =   'hello'\n\n[ section a   ]\n",
        "   field a   =   1234   ",
    ))
    .expect("config didn't parse");

    let section_a = match config.get("section a") {
        Some(v) => v,
        None => panic!("named section did not exist"),
    };

    assert_eq!(section_a.get("field a"), Some(&"1234"));

    let section_unnamed = match config.get("") {
        Some(v) => v,
        None => panic!("unnamed section did not exist"),
    };

    assert_eq!(section_unnamed.get("field outside"), Some(&"'hello'"));
}
