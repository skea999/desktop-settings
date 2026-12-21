//! Library-level Stasis RUNE parsing and schema validation tests.

use std::path::PathBuf;

use stasis_validate::{SCHEMA_VERSION, validate_content};

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, read_text};

fn case_fixture(name: &str) -> PathBuf {
    fixture("stasis-validate", name)
}

fn load_case(name: &str) -> String {
    read_text(&case_fixture(name))
}

fn assert_validation_error(source: &str, needle: &str) {
    let report = validate_content(source);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains(needle)),
        "{:?}",
        report.errors
    );
}

#[test]
fn schema_version_is_pinned_to_feralos_stasis() {
    assert_eq!(SCHEMA_VERSION, "1.6.3");
}

#[test]
fn feralos_fixture_validates() {
    let report = validate_content(&load_case("feralos-stasis.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
}

#[test]
fn upstream_1_6_3_example_validates() {
    let report = validate_content(&load_case("upstream-1.6.3-stasis.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn current_upstream_lid_grace_example_validates() {
    let report = validate_content(&load_case("lid-grace-period.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn minimal_default_block_is_valid() {
    let report = validate_content(&load_case("valid-minimal.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn top_level_variables_resolve() {
    let report = validate_content(&load_case("valid-variables.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn unknown_keys_are_rejected() {
    let report = validate_content(&load_case("invalid-unknown-key.rune"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("unknown configuration key"))
    );
}

#[test]
fn types_are_checked() {
    let report = validate_content(&load_case("invalid-type.rune"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("unsigned integer"))
    );
}

#[test]
fn malformed_indentation_and_unclosed_blocks_are_rejected() {
    let report = validate_content(&load_case("invalid-indent.rune"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("indentation"))
    );

    let report = validate_content(&load_case("invalid-unclosed.rune"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("unclosed block"))
    );
}

#[test]
fn missing_default_profile_mode_and_action_fields_are_rejected() {
    for (name, needle) in [
        ("invalid-missing-default.rune", "default"),
        ("invalid-mode.rune", "overlay"),
        ("invalid-action-field.rune", "unknown action field"),
    ] {
        let report = validate_content(&load_case(name));
        assert!(!report.valid, "{name} was accepted");
        assert!(
            report
                .errors
                .iter()
                .any(|issue| issue.message.contains(needle)),
            "{name}: {:?}",
            report.errors
        );
    }
}

#[test]
fn invalid_regex_and_syntax_are_rejected() {
    let report = validate_content(&load_case("invalid-regex.rune"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("invalid regex"))
    );

    for (source, needle) in [
        ("default:\n  command \"unterminated\nend\n", "unterminated"),
        ("default:\n  inhibit_apps [\n    \"a\"\n", "unterminated"),
        (
            "default:\n  debounce_seconds 5\n\tmonitor_media true\nend\n",
            "tabs",
        ),
        (
            "default:\n  debounce_seconds 5\n  debounce_seconds 6\nend\n",
            "duplicate",
        ),
        ("default:\nend\n\nwork:\nend\n", "empty"),
    ] {
        let report = validate_content(source);
        assert!(!report.valid, "source accepted: {source}");
        assert!(
            report
                .errors
                .iter()
                .any(|issue| issue.message.contains(needle)),
            "{needle}: {:?}",
            report.errors
        );
    }
}

#[test]
fn legacy_aliases_and_use_loginctl_warn_but_validate() {
    let report = validate_content(
        "default:\n  enable_loginctl false\n  listen_browser_dbus_inhibit true\n  suspend:\n    timeout 10\n    use_loginctl true\n  end\nend\n",
    );
    assert!(report.valid, "errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 3, "{:?}", report.warnings);
}

#[test]
fn legacy_lock_command_warns_but_validates() {
    let report = validate_content(&load_case("legacy-lock-command.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 4, "{:?}", report.warnings);
    for warning in &report.warnings {
        assert!(
            warning.message.contains("lock_command"),
            "warning: {:?}",
            warning.message
        );
        assert!(
            warning.message.contains("legacy"),
            "warning: {:?}",
            warning.message
        );
    }

    for source in [
        "default:\n  Lock-Command \"hyprlock\"\nend\n",
        "default:\n  suspend:\n    Lock_Command \"hyprlock\"\n  end\nend\n",
    ] {
        let report = validate_content(source);
        assert!(report.valid, "source: {source}: {:?}", report.errors);
        assert_eq!(report.warnings.len(), 1, "source: {source}");
        assert!(
            report.warnings[0].message.contains("lock_command"),
            "source: {source}: {:?}",
            report.warnings
        );
    }

    let report = validate_content("default:\n  lock_command true\nend\n");
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("expected a quoted string")),
        "{:?}",
        report.errors
    );
}

#[test]
fn scalar_and_global_schema_keys_cannot_name_action_blocks() {
    for name in [
        "mode",
        "Mode",
        "pause_on_lid_close",
        "pause-on-lid-close",
        "enable_dbus_inhibit",
        "game_blacklist",
        "extra_games",
        "notification_icon",
        "enable_loginctl",
        "listen_browser_dbus_inhibit",
        "use_loginctl",
        "lock_command",
        "low_power_when_idle_timeout",
        "pre_suspend_command",
        "lid_close_action",
    ] {
        let source =
            format!("default:\n  {name}:\n    timeout 10\n    command \"true\"\n  end\nend\n");
        assert_validation_error(&source, "invalid action block name");
    }
}

#[test]
fn legitimate_custom_action_block_names_remain_valid() {
    let report = validate_content(
        "default:\n  startup:\n    timeout 0\n    command \"true\"\n  end\n  lock_screen:\n    timeout 10\n    command \"hyprlock\"\n  end\n  custom_brightness_instant:\n    timeout 5\n    command \"true\"\n  end\n  my-custom_action:\n    timeout 5\n    command \"true\"\n  end\nend\n",
    );
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn legacy_aliases_at_top_level_are_rejected_with_schema_placement_error() {
    for key in [
        "enable_loginctl",
        "listen_browser_dbus_inhibit",
        "use_loginctl",
    ] {
        let report = validate_content(&format!("{key} true\ndefault:\nend\n"));
        assert!(!report.valid, "{key} accepted at top level");
        assert!(
            report
                .errors
                .iter()
                .any(|issue| issue.message.contains("only valid inside `default:`")),
            "{key}: {:?}",
            report.errors
        );
    }
}

#[test]
fn pattern_lists_accept_strings_and_regexes() {
    let report = validate_content(
        "default:\n  inhibit_apps [ \"mpv\" r\"steam_app_.*\" ]\n  media_blacklist [ ]\nend\n",
    );
    assert!(report.valid, "errors: {:?}", report.errors);

    let report = validate_content("default:\n  inhibit_apps [ 42 ]\nend\n");
    assert!(!report.valid);
}

#[test]
fn deep_inputs_fail_with_depth_errors_instead_of_overflowing() {
    let mut nested_arrays = String::from("default:\n  inhibit_apps ");
    nested_arrays.push_str(&"[".repeat(200));
    nested_arrays.push_str("\"x\"");
    nested_arrays.push_str(&"]".repeat(200));
    nested_arrays.push_str("\nend\n");
    let report = validate_content(&nested_arrays);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("depth")),
        "{:?}",
        report.errors
    );

    let mut nested_blocks = String::from("default:\n");
    for index in 0..200 {
        nested_blocks.push_str(&"  ".repeat(index + 1));
        nested_blocks.push_str(&format!("child{index}:\n"));
    }
    let report = validate_content(&nested_blocks);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("depth")),
        "{:?}",
        report.errors
    );

    let mut chain = String::new();
    for index in 0..200 {
        chain.push_str(&format!("v{index} $var.v{}\n", index + 1));
    }
    chain.push_str("v200 \"ok\"\n\ndefault:\n  startup:\n    command $var.v0\n  end\nend\n");
    let report = validate_content(&chain);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("depth")),
        "{:?}",
        report.errors
    );
}

#[test]
fn doubling_reference_expansion_is_rejected_under_depth_limit() {
    let mut source = String::from("v0 \"x\"\n");
    for index in 1..=30 {
        source.push_str(&format!(
            "v{index} [ $var.v{} $var.v{} ]\n",
            index - 1,
            index - 1
        ));
    }
    source.push_str("default:\nend\n");
    assert_validation_error(&source, "expansion");
}

#[test]
fn oversized_resolved_array_is_rejected() {
    let mut source = String::from("default:\n  inhibit_apps [");
    for _ in 0..5000 {
        source.push_str(" \"x\"");
    }
    source.push_str(" ]\nend\n");
    let report = validate_content(&source);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("array")),
        "{:?}",
        report.errors
    );
}

#[test]
fn assignments_accept_optional_equals() {
    let report = validate_content(
        "notice = \"notify-send 'Ready'\"\ndelay=17\ndefault:\n  startup:\n    timeout=0\n    command = \"$notice\"\n  end\n  suspend:\n    timeout = $var.delay\n    timeout = 60.0\n  end\nend\n",
    );
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("duplicate")),
        "{:?}",
        report.errors
    );
    let report = validate_content(
        "notice = \"notify-send 'Ready'\"\ndelay=17\ndefault:\n  startup:\n    timeout=0\n    command = \"$notice\"\n  end\n  suspend:\n    timeout = $var.delay\n    notify_seconds_before = 60.0\n  end\nend\n",
    );
    assert!(report.valid, "errors: {:?}", report.errors);
}

// Pinned rune-cfg 0.5.0 parses numbers as f64 and converts them to u64 with
// `n >= 0.0 && n <= u64::MAX as f64` then `n as u64`. That truncates fractional
// values (0.5 -> 0) and accepts 2^64 because `u64::MAX as f64` rounds up to
// 18446744073709551616.0. Keep parity with that pinned boundary.
#[test]
fn u64_fields_match_pinned_rune_cfg_float_boundaries() {
    for source in [
        "default:\n  suspend:\n    timeout 60.0\n  end\nend\n",
        "default:\n  debounce_seconds 0.5\n  suspend:\n    timeout 0.0\n  end\nend\n",
        "default:\n  suspend:\n    timeout 18446744073709551616.0\n  end\nend\n",
        "default:\n  suspend:\n    timeout 18446744073709551615\n  end\nend\n",
    ] {
        let report = validate_content(source);
        assert!(report.valid, "{source}: {:?}", report.errors);
    }
    for source in [
        "default:\n  suspend:\n    timeout -1.5\n  end\nend\n",
        "default:\n  suspend:\n    timeout 99999999999999999999999999999999999999999.0\n  end\nend\n",
        "default:\n  suspend:\n    timeout 184467440737095516160\n  end\nend\n",
    ] {
        let report = validate_content(source);
        assert!(!report.valid, "{source} was accepted");
        assert!(
            report
                .errors
                .iter()
                .any(|issue| issue.message.contains("unsigned integer")),
            "{source}: {:?}",
            report.errors
        );
    }
}

#[test]
fn wide_empty_string_array_referenced_repeatedly_is_rejected() {
    let mut source = String::from("wide [ ");
    for _ in 0..4096 {
        source.push_str("\"\" ");
    }
    source.push_str("]\ndefault:\n  inhibit_apps [");
    for _ in 0..32 {
        source.push_str(" $var.wide");
    }
    source.push_str(" ]\nend\n");
    assert_validation_error(&source, "expansion");
}

#[test]
fn escaped_dollars_remain_literal_and_do_not_resolve() {
    for source in [
        "delay 17\ndefault:\n  pre_suspend_command \"\\$delay\"\nend\n",
        "default:\n  pre_suspend_command \"\\$var.missing\"\nend\n",
        "default:\n  pre_suspend_command \"\\$env.NAME\"\nend\n",
        "default:\n  pre_suspend_command \"\\$sys.not_a_sys_key\"\nend\n",
        "default:\n  pre_suspend_command \"prefix \\$sys.not_a_sys_key suffix\"\nend\n",
        "default:\n  pre_suspend_command \"prefix \\$env suffix\"\nend\n",
        "default:\n  pre_suspend_command \"prefix \\$var.missing suffix\"\nend\n",
    ] {
        let report = validate_content(source);
        assert!(report.valid, "{source}: {:?}", report.errors);
    }
    let report = validate_content("delay 17\ndefault:\n  pre_suspend_command \"$delay\"\nend\n");
    assert!(
        !report.valid,
        "unescaped reference unexpectedly treated literally"
    );
}

#[test]
fn rune_dollar_namespaces_and_quoted_interpolation() {
    let report = validate_content(
        "notice \"notify-send 'Ready'\"\ndelay 17\ncommand_text \"true\"\ndefault:\n  pre_suspend_command \"$env.STASIS_VALIDATOR_UNSET_VALUE\"\n  startup:\n    timeout 0\n    command \"$notice\"\n  end\n  suspend:\n    timeout $var.delay\n    command $var.command_text\n  end\n  dpms:\n    timeout 1\n    command \"$sys.os\"\n    resume_command $runtime.resume\n  end\n  lock_screen:\n    timeout \"$delay\"\n    command \"$env.HOME/bin\"\n    notification \"$sys.os\"\n  end\nend\n",
    );
    assert!(report.valid, "errors: {:?}", report.errors);
    let report =
        validate_content("default:\n  debounce_seconds $env.STASIS_VALIDATOR_UNSET_VALUE\nend\n");
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("unsigned integer")),
        "{:?}",
        report.errors
    );
    for source in [
        "delay 17\ndefault:\n  suspend:\n    timeout $delay\n  end\nend\n",
        "default:\n  pre_suspend_command $bogus.value\nend\n",
        "default:\n  pre_suspend_command $sys.not_a_sys_key\nend\n",
    ] {
        let report = validate_content(source);
        assert!(!report.valid, "source accepted: {source}");
    }
}

#[test]
fn inline_interpolation_preserves_non_env_sys_namespaces_literally() {
    let report = validate_content(
        "default:\n  pre_suspend_command \"inline $var.missing $var $var. $runtime $runtime. $runtime.resume $unknown.value $env.STASIS_VALIDATOR_UNSET_VALUE $sys.os\"\nend\n",
    );
    assert!(report.valid, "errors: {:?}", report.errors);

    let report =
        validate_content("delay 160\ndefault:\n  suspend:\n    timeout \"$delay\"\n  end\nend\n");
    assert!(report.valid, "errors: {:?}", report.errors);

    let report = validate_content("default:\n  pre_suspend_command \"$var.missing\"\nend\n");
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("unknown variable")),
        "{:?}",
        report.errors
    );

    let report = validate_content("default:\n  pre_suspend_command \"$bogus.value\"\nend\n");
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("unknown namespace")),
        "{:?}",
        report.errors
    );
}

#[test]
fn bare_runtime_reference_matches_pinned_rune_cfg() {
    let report = validate_content(
        "default:\n  pre_suspend_command $runtime\n  notification_icon \"$runtime\"\nend\n",
    );
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn issue_cap_marks_truncation_only_after_the_two_hundredth_finding() {
    let mut exactly_cap = String::from("default:\n");
    for index in 0..200 {
        exactly_cap.push_str(&format!("  unknown_key_{index} true\n"));
    }
    exactly_cap.push_str("end\n");
    let report = validate_content(&exactly_cap);
    assert!(!report.valid);
    assert_eq!(report.errors.len(), 200);
    assert!(
        report
            .errors
            .iter()
            .all(|issue| !issue.message.contains("truncated")),
        "{:?}",
        report.errors
    );

    let mut over_cap = String::from("default:\n");
    for index in 0..201 {
        over_cap.push_str(&format!("  unknown_key_{index} true\n"));
    }
    over_cap.push_str("end\n");
    let report = validate_content(&over_cap);
    assert!(!report.valid);
    assert_eq!(report.errors.len(), 201);
    assert!(report.errors[200].message.contains("truncated"));
}

#[test]
fn issue_lists_are_capped_with_truncation_marker() {
    let mut source = String::from("default:\n");
    for index in 0..300 {
        source.push_str(&format!("  unknown_key_{index} true\n"));
    }
    source.push_str("end\n");
    let report = validate_content(&source);
    assert!(!report.valid);
    assert_eq!(report.errors.len(), 201);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("truncated"))
    );
    let value = serde_json::to_value(&report).expect("encode report");
    let errors = value.get("errors").and_then(|item| item.as_array());
    assert_eq!(errors.map(Vec::len), Some(201));
}

#[test]
fn shell_punctuation_in_strings_survives() {
    let report = validate_content(
        "default:\n  suspend:\n    timeout 1\n    command \"printf '%s' '$UNSET_SHELL_NAME.' '${UNSET_SHELL_NAME}' '$(date)' '$?' '$1' '$$'\"\n  end\nend\n",
    );
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn many_unique_keys_parse_and_duplicate_detection_stays_linear() {
    let mut source = String::new();
    for index in 0..2000 {
        source.push_str(&format!("variable_{index} {index}\n"));
    }
    source.push_str("default:\n  monitor_media true\nend\n");
    let report = validate_content(&source);
    assert!(report.valid, "errors: {:?}", report.errors);

    let duplicate = format!("{source}variable_1999 1\n");
    let report = validate_content(&duplicate);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("duplicate top-level variable")),
        "{:?}",
        report.errors
    );

    let mut block = String::from("default:\n");
    for index in 0..1000 {
        block.push_str(&format!("  unknown_key_{index} \"value\"\n"));
    }
    block.push_str("  unknown_key_500 \"again\"\nend\n");
    let report = validate_content(&block);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("duplicate key")),
        "{:?}",
        report.errors
    );
}
