//! Lossless TOML diff/merge shared by typed models.

use serde::{Serialize, de::DeserializeOwned};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value};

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
        if let Some(old_item) = old.get(&key) {
            clear_removed(target, &key, old_item);
        }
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

/// Drop managed keys from a table that is absent in the desired values.
///
/// Unknown keys and comments in the source table survive; the table itself is
/// pruned only when no entries remain.
fn clear_removed(target: &mut Table, key: &str, old: &Item) {
    if let Item::Table(old_table) = old
        && let Some(Item::Table(target_table)) = target.get_mut(key)
    {
        clear_table(target_table, old_table);
        let empty = target_table.is_empty();
        if empty {
            target.remove(key);
        }
        return;
    }
    target.remove(key);
}

fn clear_table(target: &mut Table, old: &Table) {
    for (key, old_item) in old {
        if let Item::Table(old_table) = old_item
            && let Some(Item::Table(target_table)) = target.get_mut(key)
        {
            clear_table(target_table, old_table);
            let empty = target_table.is_empty();
            if empty {
                target.remove(key);
            }
            continue;
        }
        target.remove(key);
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
        && target_tables.len() == old_tables.len()
    {
        merge_array_of_tables(target_tables, old_tables, desired_tables);
    } else {
        replace_item(target, desired);
    }
}

/// Reconcile array-of-tables entries by stable `name` identity, then index.
///
/// Existing table nodes are moved instead of cloned so their comments,
/// formatting, and unknown keys follow the entry through edits, additions,
/// deletions, and reordering.
fn merge_array_of_tables(target: &mut ArrayOfTables, old: &ArrayOfTables, desired: &ArrayOfTables) {
    let mut existing: Vec<Option<Table>> = Vec::with_capacity(target.len());
    while !target.is_empty() {
        existing.push(Some(target.remove(0)));
    }
    let old_tables: Vec<&Table> = old.iter().collect();
    let desired_tables: Vec<&Table> = desired.iter().collect();
    let mut used = vec![false; existing.len()];
    let mut pairs: Vec<Option<usize>> = vec![None; desired_tables.len()];

    for (desired_index, desired_table) in desired_tables.iter().enumerate() {
        let Some(name) = table_identity(desired_table) else {
            continue;
        };
        if let Some(old_index) = old_tables
            .iter()
            .enumerate()
            .find_map(|(index, old_table)| {
                (!used[index] && table_identity(old_table) == Some(name)).then_some(index)
            })
        {
            used[old_index] = true;
            pairs[desired_index] = Some(old_index);
        }
    }

    for (desired_index, desired_table) in desired_tables.iter().enumerate() {
        if pairs[desired_index].is_some() {
            continue;
        }
        let preferred = if desired_index < old_tables.len()
            && !used[desired_index]
            && table_identity(old_tables[desired_index]) == table_identity(desired_table)
        {
            Some(desired_index)
        } else {
            (0..old_tables.len()).find(|&index| {
                !used[index] && table_identity(old_tables[index]) == table_identity(desired_table)
            })
        };
        if let Some(old_index) = preferred {
            used[old_index] = true;
            pairs[desired_index] = Some(old_index);
        }
    }

    for (desired_index, desired_table) in desired_tables.iter().enumerate() {
        match pairs[desired_index] {
            Some(old_index) => {
                let mut table = existing[old_index]
                    .take()
                    .expect("paired existing array-of-tables entry");
                merge_table(&mut table, old_tables[old_index], desired_table);
                clear_positions(&mut table);
                target.push(table);
            }
            None => {
                let mut table = (*desired_table).clone();
                clear_positions(&mut table);
                target.push(table);
            }
        }
    }
}

fn clear_positions(table: &mut Table) {
    table.set_position(None);
    for (_, item) in table.iter_mut() {
        match item {
            Item::Table(table) => clear_positions(table),
            Item::ArrayOfTables(tables) => {
                for table in tables.iter_mut() {
                    clear_positions(table);
                }
            }
            _ => {}
        }
    }
}

fn table_identity(table: &Table) -> Option<&str> {
    table
        .get("name")
        .and_then(Item::as_value)
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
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
