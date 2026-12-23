// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) Kenny Levinsen and contributors
// Copyright (C) 2026 skea999
//
// Upstream `inish` config parser adapted from greetd `inish/src/lib.rs` at
// tag `0.10.3` (commit `08efe60feceea8c81f9571c666880ff1e1c2e3ff`).
// The parser body is kept close to upstream; only visibility was widened
// and the inline test module moved to `tests/greetd-validate/upstream.rs`.

use std::{collections::HashMap, error::Error};

fn parse_field(line: &str) -> Result<(&str, &str), Box<dyn Error>> {
    let split = match line.find('=') {
        Some(v) => v,
        None => return Err("expected equals sign on line, but found none".into()),
    };

    let (key, value) = line.split_at(split);
    let (key, value) = (key.trim(), value.trim_matches('=').trim());

    Ok((key, value))
}

pub type InishSection<'a> = HashMap<&'a str, &'a str>;
pub type Inish<'a> = HashMap<&'a str, InishSection<'a>>;

pub fn parse<'a>(s: &'a str) -> Result<Inish<'a>, Box<dyn Error>> {
    let mut sections: Inish<'a> = HashMap::new();
    let mut current_section = HashMap::new();
    let mut current_section_name = "";

    for line in s.lines() {
        let line = line.trim();
        let mut chars = line.chars();
        let start = chars.next();
        let end = chars.last();
        match (start, end) {
            (Some('#'), _) => continue,
            (Some('['), Some(']')) => {
                sections.insert(current_section_name, current_section);
                current_section = HashMap::new();
                let len = line.len();
                current_section_name = line[1..len - 1].trim();
            }
            (Some('['), v) => {
                return Err(format!(
                    "expected Some(']') to terminate section name, but got {:?}",
                    v
                )
                .into());
            }
            _ if line.is_empty() => continue,
            _ => {
                let (key, value) = parse_field(line)?;
                current_section.insert(key, value);
            }
        }
    }

    sections.insert(current_section_name, current_section);
    Ok(sections)
}
