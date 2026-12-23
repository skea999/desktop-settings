// SPDX-License-Identifier: GPL-3.0-or-later
//! Raffi YAML schema validation against the embedded v0.27.0 schema.

use std::cmp::Reverse;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::{Map, Value};
use yaml_rust2::YamlLoader;
use yaml_rust2::yaml::Yaml;

use crate::report::{ValidationIssue, ValidationReport, push_issue};

const SCHEMA_JSON: &str = include_str!("raffi-schema.json");
const MAX_DEPTH: usize = 64;

fn schema() -> &'static Value {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        serde_json::from_str(SCHEMA_JSON).expect("embedded Raffi schema must be valid JSON")
    })
}

pub(crate) fn validate_content(content: &str) -> ValidationReport {
    let documents = match YamlLoader::load_from_str(content) {
        Ok(documents) => documents,
        Err(error) => return ValidationReport::invalid(format!("invalid YAML: {error}")),
    };
    if documents.len() != 1 {
        return ValidationReport::invalid(if documents.is_empty() {
            "expected a YAML document".to_owned()
        } else {
            "multiple YAML documents are not supported".to_owned()
        });
    }
    let mut value = match yaml_to_json(&documents[0], 0) {
        Ok(value) => value,
        Err(error) => return ValidationReport::invalid(error),
    };
    if !value.is_object() {
        return ValidationReport::invalid("YAML root must be a mapping");
    }
    migrate_v0(&mut value);
    let root = schema();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    validate_node(root, root, &value, "", 0, &mut errors, &mut warnings);
    validate_semantics(&value, &mut errors);
    ValidationReport::from_issues(errors, warnings)
}

fn yaml_to_json(yaml: &Yaml, depth: usize) -> Result<Value, String> {
    if depth > MAX_DEPTH {
        return Err(format!("YAML nesting exceeds {MAX_DEPTH} levels"));
    }
    match yaml {
        Yaml::Null => Ok(Value::Null),
        Yaml::Boolean(value) => Ok(Value::Bool(*value)),
        Yaml::Integer(value) => Ok(Value::from(*value)),
        Yaml::Real(text) => {
            let value: f64 = text
                .parse()
                .map_err(|_| format!("invalid YAML number: {text}"))?;
            if !value.is_finite() {
                return Err(format!("non-finite YAML number: {text}"));
            }
            serde_json::Number::from_f64(value)
                .map(Value::Number)
                .ok_or_else(|| format!("invalid YAML number: {text}"))
        }
        Yaml::String(value) => Ok(Value::String(value.clone())),
        Yaml::Array(items) => items
            .iter()
            .map(|item| yaml_to_json(item, depth + 1))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Yaml::Hash(map) => {
            let mut object = Map::new();
            for (key, value) in map {
                let key = match key {
                    Yaml::String(key) => key.clone(),
                    _ => return Err("YAML mapping keys must be strings".to_owned()),
                };
                object.insert(key, yaml_to_json(value, depth + 1)?);
            }
            Ok(Value::Object(object))
        }
        _ => Err("unsupported YAML node".to_owned()),
    }
}

/// Mirror upstream `--check-config` migration: a versionless flat config moves
/// top-level launcher entries under `launchers` and gets `version: 1`.
fn migrate_v0(root: &mut Value) {
    let Some(object) = root.as_object_mut() else {
        return;
    };
    if object.contains_key("version") {
        return;
    }
    let reserved = ["general", "addons", "version", "launchers"];
    let keys: Vec<String> = object
        .keys()
        .filter(|key| !reserved.contains(&key.as_str()))
        .cloned()
        .collect();
    let mut launchers = match object.remove("launchers") {
        Some(Value::Object(existing)) => existing,
        _ => Map::new(),
    };
    for key in keys {
        if let Some(value) = object.remove(&key) {
            launchers.insert(key, value);
        }
    }
    object.insert("version".to_owned(), Value::from(1));
    object.insert("launchers".to_owned(), Value::Object(launchers));
}

fn resolve<'a>(mut node: &'a Value, root: &'a Value) -> &'a Value {
    for _ in 0..16 {
        let Some(reference) = node.get("$ref").and_then(Value::as_str) else {
            break;
        };
        let Some(name) = reference.strip_prefix("#/$defs/") else {
            break;
        };
        let Some(resolved) = root.get("$defs").and_then(|defs| defs.get(name)) else {
            break;
        };
        node = resolved;
    }
    node
}

fn child_path(parent: &str, key: &str) -> String {
    if parent.is_empty() {
        key.to_owned()
    } else {
        format!("{parent}.{key}")
    }
}

fn item_path(parent: &str, index: usize) -> String {
    format!("{parent}[{index}]")
}

fn type_matches(expected: &str, value: &Value) -> bool {
    match expected {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "integer" => {
            value.is_i64()
                || value.is_u64()
                || value
                    .as_f64()
                    .is_some_and(|number| number.is_finite() && number.fract() == 0.0)
        }
        "number" => value.is_number(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        _ => true,
    }
}

fn expected_type(type_schema: &Value) -> String {
    match type_schema {
        Value::String(kind) => kind.clone(),
        Value::Array(kinds) => kinds
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" or "),
        _ => "valid value".to_owned(),
    }
}

fn value_matches_type(type_schema: &Value, value: &Value) -> bool {
    match type_schema {
        Value::String(expected) => type_matches(expected, value),
        Value::Array(expected) => expected
            .iter()
            .filter_map(Value::as_str)
            .any(|kind| type_matches(kind, value)),
        _ => true,
    }
}

fn schema_labels(branches: &[Value], root: &Value) -> Option<String> {
    let mut labels = Vec::new();
    for branch in branches {
        let branch = resolve(branch, root);
        if let Some(constant) = branch.get("const") {
            labels.push(format!("`{constant}`"));
        } else if let Some(values) = branch.get("enum").and_then(Value::as_array) {
            for value in values {
                labels.push(format!("`{value}`"));
            }
        } else {
            return None;
        }
    }
    Some(labels.join(", "))
}

fn branch_score(errors: &[ValidationIssue]) -> (usize, Reverse<usize>) {
    let depth = errors
        .iter()
        .filter_map(|issue| issue.path.as_deref())
        .map(str::len)
        .max()
        .unwrap_or(0);
    (errors.len(), Reverse(depth))
}

struct BranchResult {
    matches: Vec<Vec<ValidationIssue>>,
    failures: Vec<Vec<ValidationIssue>>,
}

fn evaluate_branches(
    branches: &[Value],
    root: &Value,
    value: &Value,
    path: &str,
    depth: usize,
) -> BranchResult {
    let mut result = BranchResult {
        matches: Vec::new(),
        failures: Vec::new(),
    };
    for branch in branches {
        let mut branch_errors = Vec::new();
        let mut branch_warnings = Vec::new();
        validate_node(
            branch,
            root,
            value,
            path,
            depth + 1,
            &mut branch_errors,
            &mut branch_warnings,
        );
        if branch_errors.is_empty() {
            result.matches.push(branch_warnings);
        } else {
            result.failures.push(branch_errors);
        }
    }
    result
}

fn report_failed_branch(
    failures: &[Vec<ValidationIssue>],
    path: &str,
    errors: &mut Vec<ValidationIssue>,
) {
    if let Some(branch_errors) = failures.iter().min_by_key(|errors| branch_score(errors)) {
        for error in branch_errors {
            push_issue(errors, error.clone());
        }
    } else {
        push_issue(
            errors,
            ValidationIssue::at(path, "value does not match any allowed schema"),
        );
    }
}

fn validate_node(
    node: &Value,
    root: &Value,
    value: &Value,
    path: &str,
    depth: usize,
    errors: &mut Vec<ValidationIssue>,
    warnings: &mut Vec<ValidationIssue>,
) {
    if depth > MAX_DEPTH {
        push_issue(
            errors,
            ValidationIssue::at(path, format!("nesting exceeds {MAX_DEPTH} levels")),
        );
        return;
    }
    let node = resolve(node, root);

    if let Some(branches) = node.get("anyOf").and_then(Value::as_array) {
        let evaluated = evaluate_branches(branches, root, value, path, depth);
        if let Some(warnings_from_branch) = evaluated.matches.first() {
            for warning in warnings_from_branch {
                push_issue(warnings, warning.clone());
            }
        } else {
            report_failed_branch(&evaluated.failures, path, errors);
        }
        return;
    }

    if let Some(branches) = node.get("oneOf").and_then(Value::as_array) {
        let evaluated = evaluate_branches(branches, root, value, path, depth);
        match evaluated.matches.as_slice() {
            [warnings_from_branch] => {
                for warning in warnings_from_branch {
                    push_issue(warnings, warning.clone());
                }
            }
            [] => {
                if let Some(labels) = schema_labels(branches, root) {
                    push_issue(
                        errors,
                        ValidationIssue::at(
                            path,
                            format!("invalid value; expected one of {labels}"),
                        ),
                    );
                } else {
                    report_failed_branch(&evaluated.failures, path, errors);
                }
            }
            _ => {
                push_issue(
                    errors,
                    ValidationIssue::at(path, "value matches more than one allowed option"),
                );
            }
        }
        return;
    }

    if let Some(type_schema) = node.get("type")
        && !value_matches_type(type_schema, value)
    {
        push_issue(
            errors,
            ValidationIssue::at(path, format!("expected {}", expected_type(type_schema))),
        );
        return;
    }

    if let Some(constant) = node.get("const")
        && value != constant
    {
        push_issue(
            errors,
            ValidationIssue::at(path, format!("expected `{constant}`")),
        );
        return;
    }

    if let Some(allowed) = node.get("enum").and_then(Value::as_array)
        && !allowed.contains(value)
    {
        let values = allowed
            .iter()
            .map(|item| format!("`{item}`"))
            .collect::<Vec<_>>()
            .join(", ");
        push_issue(
            errors,
            ValidationIssue::at(path, format!("must be one of {values}")),
        );
        return;
    }

    if let Some(number) = value.as_f64() {
        if let Some(minimum) = node.get("minimum").and_then(Value::as_f64)
            && number < minimum
        {
            push_issue(
                errors,
                ValidationIssue::at(path, format!("{number} is less than minimum {minimum}")),
            );
        }
        if let Some(maximum) = node.get("maximum").and_then(Value::as_f64)
            && number > maximum
        {
            push_issue(
                errors,
                ValidationIssue::at(path, format!("{number} exceeds maximum {maximum}")),
            );
        }
        if let Some(format) = node.get("format").and_then(Value::as_str) {
            let valid = match format {
                "uint" | "uint64" => number >= 0.0 && number.fract() == 0.0,
                "uint32" => number >= 0.0 && number.fract() == 0.0 && number <= f64::from(u32::MAX),
                "float" => number.is_finite(),
                _ => true,
            };
            if !valid {
                push_issue(
                    errors,
                    ValidationIssue::at(path, format!("invalid {format} value: {number}")),
                );
            }
        }
    }

    if let Some(items) = value.as_array() {
        if let Some(item_schema) = node.get("items") {
            for (index, item) in items.iter().enumerate() {
                validate_node(
                    item_schema,
                    root,
                    item,
                    &item_path(path, index),
                    depth + 1,
                    errors,
                    warnings,
                );
            }
        }
        return;
    }

    if let Some(object) = value.as_object() {
        if let Some(required) = node.get("required").and_then(Value::as_array) {
            for key in required.iter().filter_map(Value::as_str) {
                if !object.contains_key(key) {
                    push_issue(
                        errors,
                        ValidationIssue::at(
                            child_path(path, key),
                            format!("missing required key `{key}`"),
                        ),
                    );
                }
            }
        }
        let properties = node.get("properties").and_then(Value::as_object);
        let additional = node.get("additionalProperties");
        for (key, item) in object {
            let item_path = child_path(path, key);
            if let Some(property_schema) = properties.and_then(|properties| properties.get(key)) {
                validate_node(
                    property_schema,
                    root,
                    item,
                    &item_path,
                    depth + 1,
                    errors,
                    warnings,
                );
            } else if let Some(additional) = additional {
                if additional == &Value::Bool(false) {
                    push_issue(
                        warnings,
                        ValidationIssue::at(
                            &item_path,
                            format!("unknown configuration key: {key}"),
                        ),
                    );
                } else if additional.is_object() {
                    validate_node(
                        additional,
                        root,
                        item,
                        &item_path,
                        depth + 1,
                        errors,
                        warnings,
                    );
                }
            }
        }
    }
}

fn validate_semantics(root: &Value, errors: &mut Vec<ValidationIssue>) {
    let Some(clipboard) = root
        .get("addons")
        .and_then(Value::as_object)
        .and_then(|addons| addons.get("clipboard"))
        .and_then(Value::as_object)
    else {
        return;
    };
    for key in ["exclude_patterns", "temporary_patterns"] {
        let Some(patterns) = clipboard.get(key).and_then(Value::as_array) else {
            continue;
        };
        for (index, pattern) in patterns.iter().enumerate() {
            let Some(pattern) = pattern.as_str() else {
                continue;
            };
            if let Err(error) = Regex::new(pattern) {
                push_issue(
                    errors,
                    ValidationIssue::at(
                        format!("addons.clipboard.{key}[{index}]"),
                        format!("invalid regex: {error}"),
                    ),
                );
            }
        }
    }
    if let Some(timeout) = clipboard.get("temporary_timeout").and_then(Value::as_u64) {
        if timeout == 0 {
            push_issue(
                errors,
                ValidationIssue::at(
                    "addons.clipboard.temporary_timeout",
                    "must be greater than zero",
                ),
            );
        } else if timeout > i64::MAX as u64 {
            push_issue(
                errors,
                ValidationIssue::at(
                    "addons.clipboard.temporary_timeout",
                    format!("{timeout} is too large to be a number of seconds"),
                ),
            );
        }
    }
}
