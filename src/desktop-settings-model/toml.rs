//! Lossless TOML diff/merge shared by typed models.

use serde::{Serialize, de::DeserializeOwned};
use toml_edit::{DocumentMut, Item, Table};

use crate::error::Error;

/// Return the source unchanged when values match; otherwise merge changed keys.
pub(crate) fn apply_values<T>(
    source: &str,
    document: &DocumentMut,
    old: &T,
    desired: &T,
) -> Result<String, Error>
where
    T: Serialize + DeserializeOwned + PartialEq,
{
    if old == desired {
        return Ok(source.to_owned());
    }
    render(document, old, desired)
}

/// Render typed values into an existing document, changing only changed keys.
pub(crate) fn render<T>(document: &DocumentMut, old: &T, desired: &T) -> Result<String, Error>
where
    T: Serialize + DeserializeOwned + PartialEq,
{
    let old = serialize(old)?;
    let desired = serialize(desired)?;
    let mut document = document.clone();
    merge_table(document.as_table_mut(), old.as_table(), desired.as_table());
    Ok(document.to_string())
}

fn serialize<T: Serialize>(values: &T) -> Result<DocumentMut, Error> {
    let text = toml::to_string(values)
        .map_err(|error| Error::Invalid(format!("cannot serialize TOML values: {error}")))?;
    text.parse::<DocumentMut>()
        .map_err(|error| Error::Invalid(format!("cannot serialize TOML values: {error}")))
}

fn merge_table(target: &mut Table, old: &Table, desired: &Table) {
    let removed: Vec<String> = old
        .iter()
        .filter(|(key, _)| !desired.contains_key(key))
        .map(|(key, _)| key.to_owned())
        .collect();
    for key in removed {
        target.remove(&key);
    }

    for (key, desired_item) in desired {
        match (old.get(key), target.get_mut(key)) {
            (Some(old_item), Some(target_item)) => merge_item(target_item, old_item, desired_item),
            _ => {
                target.insert(key, desired_item.clone());
            }
        }
    }
}

fn merge_item(target: &mut Item, old: &Item, desired: &Item) {
    if items_equal(old, desired) {
        return;
    }
    if let Item::Table(target_table) = target
        && let (Item::Table(old_table), Item::Table(desired_table)) = (old, desired)
    {
        merge_table(target_table, old_table, desired_table);
    } else if let Item::ArrayOfTables(target_tables) = target
        && let (Item::ArrayOfTables(old_tables), Item::ArrayOfTables(desired_tables)) =
            (old, desired)
        && old_tables.len() == desired_tables.len()
        && target_tables.len() == old_tables.len()
    {
        for ((target, old), desired) in target_tables.iter_mut().zip(old_tables).zip(desired_tables)
        {
            merge_table(target, old, desired);
        }
    } else {
        replace_item(target, desired);
    }
}

fn items_equal(left: &Item, right: &Item) -> bool {
    match (left, right) {
        (Item::Table(left), Item::Table(right)) => tables_equal(left, right),
        (Item::ArrayOfTables(left), Item::ArrayOfTables(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right.iter())
                    .all(|(left, right)| tables_equal(left, right))
        }
        _ => left.to_string() == right.to_string(),
    }
}

fn tables_equal(left: &Table, right: &Table) -> bool {
    left.len() == right.len()
        && left.iter().all(|(key, left_item)| {
            right
                .get(key)
                .is_some_and(|right_item| items_equal(left_item, right_item))
        })
}

fn replace_item(target: &mut Item, desired: &Item) {
    if let (Some(old_value), Some(new_value)) = (target.as_value(), desired.as_value()) {
        let mut value = new_value.clone();
        *value.decor_mut() = old_value.decor().clone();
        *target = Item::Value(value);
    } else {
        *target = desired.clone();
    }
}
