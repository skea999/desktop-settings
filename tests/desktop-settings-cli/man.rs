//! Man page coverage for the dsctl CLI surface.

use std::collections::BTreeSet;

use clap::CommandFactory;
use desktop_settings_cli::Cli;

const MAN_PAGE: &str = include_str!("../../man/dsctl.1");

fn collect_command(
    command: &clap::Command,
    commands: &mut BTreeSet<String>,
    options: &mut BTreeSet<String>,
    values: &mut BTreeSet<String>,
) {
    for subcommand in command.get_subcommands() {
        commands.insert(subcommand.get_name().to_owned());
        collect_command(subcommand, commands, options, values);
    }
    for argument in command.get_arguments() {
        if let Some(long) = argument.get_long() {
            options.insert(long.to_owned());
        }
        for value in argument.get_possible_values() {
            for name in value.get_name_and_aliases() {
                values.insert(name.to_owned());
            }
        }
    }
}

fn man_tokens(man: &str) -> BTreeSet<String> {
    let normalized = man.replace("\\-", "-");
    let mut tokens = BTreeSet::new();
    let mut current = String::new();
    for character in normalized.chars() {
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
            current.push(character);
        } else if !current.is_empty() {
            tokens.insert(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.insert(current);
    }
    tokens
}

#[test]
fn man_page_covers_every_cli_command_option_and_value() {
    let command = Cli::command();
    let mut commands = BTreeSet::new();
    let mut options = BTreeSet::new();
    let mut values = BTreeSet::new();
    collect_command(&command, &mut commands, &mut options, &mut values);
    assert!(!commands.is_empty());
    assert!(!options.is_empty());

    let normalized_man = MAN_PAGE.replace("\\-", "-");
    let tokens = man_tokens(MAN_PAGE);
    for command_name in &commands {
        assert!(
            tokens.contains(command_name),
            "man/dsctl.1 missing command {command_name}"
        );
    }
    for option in &options {
        assert!(
            normalized_man.contains(&format!("--{option}")),
            "man/dsctl.1 missing option --{option}"
        );
    }
    for value in &values {
        assert!(
            tokens.contains(value),
            "man/dsctl.1 missing value or alias {value}"
        );
    }
    assert!(MAN_PAGE.starts_with(".TH DSCTL 1"));
    assert!(MAN_PAGE.contains(&format!("dsctl {}", env!("CARGO_PKG_VERSION"))));
}
