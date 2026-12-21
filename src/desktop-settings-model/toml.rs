//! Lossless TOML diff/merge shared by typed models.

use serde::{Serialize, de::DeserializeOwned};
use std::collections::{HashMap, VecDeque};
use toml_edit::{ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value};

use crate::error::Error;

/// Adapter between a lossless TOML config struct and the shared helpers.
pub(crate) trait TomlConfig {
    type Values: DeserializeOwned;
    fn from_parts(source: String, document: DocumentMut, values: Self::Values) -> Self;
    fn parts(&self) -> (&str, &DocumentMut, &Self::Values);
}

/// Implement [`TomlConfig`] for a config struct with `source`, `document`, and
/// `values` fields.
macro_rules! impl_toml_config {
    ($config:ty, $values:ty) => {
        impl crate::toml::TomlConfig for $config {
            type Values = $values;

            fn from_parts(source: String, document: DocumentMut, values: $values) -> Self {
                Self {
                    source,
                    document,
                    values,
                }
            }

            fn parts(&self) -> (&str, &DocumentMut, &$values) {
                (&self.source, &self.document, &self.values)
            }
        }
    };
}

pub(crate) use impl_toml_config;

/// Parse a lossless TOML document and its typed values without semantic checks.
pub(crate) fn parse_lossless<C: TomlConfig>(
    source: impl Into<String>,
    label: &str,
) -> Result<C, Error> {
    let source = source.into();
    let document = source
        .parse::<DocumentMut>()
        .map_err(|error| Error::Invalid(format!("invalid {label} TOML: {error}")))?;
    let values = parse_values::<C::Values>(&source, label)?;
    Ok(C::from_parts(source, document, values))
}

/// Parse typed values from source without cloning the lossless document.
pub(crate) fn parse_values<T: DeserializeOwned>(source: &str, label: &str) -> Result<T, Error> {
    toml_edit::de::from_str(source)
        .map_err(|error| Error::Invalid(format!("invalid {label} config: {error}")))
}

/// Cached serialized baseline values for repeated lossless TOML renders.
///
/// The cache is tied to one parsed baseline config. Rebuild it whenever the
/// baseline source/values change (reload, draft replacement, or apply).
#[doc(hidden)]
#[derive(Debug, Clone, Default)]
pub struct TomlRenderCache {
    baseline: Option<DocumentMut>,
    baseline_source: Option<String>,
}

impl TomlRenderCache {
    /// Create an empty cache that fills itself on first use.
    #[doc(hidden)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Pre-serialize baseline values so the first render also avoids old-value
    /// serialization.
    #[doc(hidden)]
    pub fn from_values<T: Serialize>(values: &T) -> Result<Self, Error> {
        Ok(Self {
            baseline: Some(serialize(values)?),
            baseline_source: None,
        })
    }

    /// Whether baseline serialization is present.
    #[doc(hidden)]
    #[must_use]
    pub fn is_initialized(&self) -> bool {
        self.baseline.is_some()
    }
}

/// Validate, render, and reparse a changed TOML config using a cached baseline.
pub(crate) fn apply_checked_cached<C>(
    config: &C,
    cache: &mut TomlRenderCache,
    values: &C::Values,
    validate: impl FnOnce(&C::Values) -> Result<(), Error>,
    validate_rendered: impl FnOnce(&str) -> Result<(), Error>,
) -> Result<String, Error>
where
    C: TomlConfig,
    C::Values: Serialize + PartialEq,
{
    let (source, document, current) = config.parts();
    validate(values)?;
    match &cache.baseline_source {
        Some(bound) if bound != source => {
            return Err(Error::Invalid(
                "TOML render cache belongs to a different baseline config".to_owned(),
            ));
        }
        Some(_) => {}
        None => {
            if let Some(baseline) = cache.baseline.as_ref() {
                if baseline.to_string() != serialize(current)?.to_string() {
                    return Err(Error::Invalid(
                        "TOML render cache does not match the baseline values".to_owned(),
                    ));
                }
            } else {
                cache.baseline = Some(serialize(current)?);
            }
            cache.baseline_source = Some(source.to_owned());
        }
    }
    if current == values {
        return Ok(source.to_owned());
    }
    let rendered = render_cached(document, cache, current, values)?;
    validate_rendered(&rendered)?;
    Ok(rendered)
}

/// Render typed values into an existing document, changing only changed keys.
pub(crate) fn render<T>(document: &DocumentMut, old: &T, desired: &T) -> Result<String, Error>
where
    T: Serialize + DeserializeOwned + PartialEq,
{
    let mut cache = TomlRenderCache::from_values(old)?;
    render_cached(document, &mut cache, old, desired)
}

/// Render typed values into a document while reusing the cached serialized
/// baseline old-value document.
pub(crate) fn render_cached<T>(
    document: &DocumentMut,
    cache: &mut TomlRenderCache,
    old: &T,
    desired: &T,
) -> Result<String, Error>
where
    T: Serialize,
{
    if cache.baseline.is_none() {
        cache.baseline = Some(serialize(old)?);
    }
    let desired = serialize(desired)?;
    let mut document = document.clone();
    let Some(baseline) = cache.baseline.as_ref() else {
        return Err(Error::Invalid(
            "cannot populate TOML render baseline cache".to_owned(),
        ));
    };
    merge_table(
        document.as_table_mut(),
        baseline.as_table(),
        desired.as_table(),
    );
    Ok(document.to_string())
}

fn serialize<T: Serialize>(values: &T) -> Result<DocumentMut, Error> {
    let text = toml::to_string(values)
        .map_err(|error| Error::Invalid(format!("cannot serialize TOML values: {error}")))?;
    text.parse::<DocumentMut>()
        .map_err(|error| Error::Invalid(format!("cannot serialize TOML values: {error}")))
}

fn merge_table(target: &mut Table, old: &Table, desired: &Table) {
    merge_table_like(target, old, desired, false);
}

fn merge_table_like(
    target: &mut dyn TableLike,
    old: &dyn TableLike,
    desired: &dyn TableLike,
    inline: bool,
) {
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

    for (key, desired_item) in desired.iter() {
        if let Some(old_item) = old.get(key) {
            if items_equal(old_item, desired_item) {
                continue;
            }
            if let Some(target_item) = target.get_mut(key) {
                merge_item(target_item, old_item, desired_item);
                continue;
            }
        }
        let item = if inline {
            item_value(desired_item).map(Item::Value)
        } else {
            Some(desired_item.clone())
        };
        if let Some(item) = item {
            target.insert(key, item);
        }
    }
}

/// Drop managed keys from a table that is absent in the desired values.
///
/// Unknown keys and comments in the source table survive; the table itself is
/// pruned only when no entries remain.
fn clear_removed(target: &mut dyn TableLike, key: &str, old: &Item) {
    let remove =
        if let (Some(old_child), Some(target_item)) = (old.as_table_like(), target.get_mut(key)) {
            if let Some(target_child) = target_item.as_table_like_mut() {
                clear_table_like(target_child, old_child);
                target_child.is_empty()
            } else {
                true
            }
        } else {
            true
        };
    if remove {
        target.remove(key);
    }
}

fn clear_table_like(target: &mut dyn TableLike, old: &dyn TableLike) {
    for (key, old_item) in old.iter() {
        clear_removed(target, key, old_item);
    }
}

fn merge_item(target: &mut Item, old: &Item, desired: &Item) {
    if items_equal(old, desired) {
        return;
    }
    if let (Some(old_table), Some(desired_table)) = (old.as_table_like(), desired.as_table_like()) {
        let inline = target.is_inline_table();
        if let Some(target_table) = target.as_table_like_mut() {
            merge_table_like(target_table, old_table, desired_table, inline);
            return;
        }
    }
    if let Item::Value(Value::Array(target_array)) = target
        && target_array.iter().all(Value::is_inline_table)
        && let (Some(old_tables), Some(desired_tables)) =
            (item_table_list(old), item_table_list(desired))
    {
        merge_inline_table_array(target_array, &old_tables, &desired_tables);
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

/// Return table entries for an array-of-tables or an array of inline tables.
fn item_table_list(item: &Item) -> Option<Vec<&dyn TableLike>> {
    match item {
        Item::ArrayOfTables(tables) => {
            Some(tables.iter().map(|table| table as &dyn TableLike).collect())
        }
        Item::Value(Value::Array(array)) => array
            .iter()
            .map(|value| value.as_inline_table().map(|table| table as &dyn TableLike))
            .collect(),
        _ => None,
    }
}

/// Merge an inline array of tables while keeping its inline representation.
fn merge_inline_table_array(
    target_array: &mut toml_edit::Array,
    old_tables: &[&dyn TableLike],
    desired_tables: &[&dyn TableLike],
) {
    let pairs = pair_table_entries(old_tables, desired_tables);
    let mut existing: Vec<Option<Value>> = target_array.iter().cloned().map(Some).collect();
    target_array.clear();
    for (desired_index, desired_table) in desired_tables.iter().enumerate() {
        let value = if let Some(old_index) = pairs[desired_index] {
            let existing_value = existing
                .get_mut(old_index)
                .and_then(Option::take)
                .filter(|value| value.is_inline_table());
            match existing_value {
                Some(mut value) => {
                    if let Some(target_table) = value.as_inline_table_mut() {
                        merge_table_like(target_table, old_tables[old_index], *desired_table, true);
                    }
                    value
                }
                None => Value::InlineTable(table_to_inline(*desired_table)),
            }
        } else {
            Value::InlineTable(table_to_inline(*desired_table))
        };
        target_array.push_formatted(value);
    }
}

fn item_value(item: &Item) -> Option<Value> {
    match item {
        Item::Value(value) => Some(value.clone()),
        Item::Table(table) => Some(Value::InlineTable(table_to_inline(table))),
        Item::ArrayOfTables(tables) => {
            let mut array = toml_edit::Array::new();
            for table in tables.iter() {
                array.push(Value::InlineTable(table_to_inline(table)));
            }
            Some(Value::Array(array))
        }
        Item::None => None,
    }
}

fn table_to_inline(table: &dyn TableLike) -> InlineTable {
    let mut inline = InlineTable::new();
    for (key, item) in table.iter() {
        if let Some(value) = item_value(item) {
            inline.insert(key, value);
        }
    }
    inline
}

/// Reconcile array-of-tables entries by stable `name` identity, then index.
///
/// Existing table nodes are moved instead of cloned so their comments,
/// formatting, and unknown keys follow the entry through edits, additions,
/// deletions, and reordering.
fn merge_array_of_tables(target: &mut ArrayOfTables, old: &ArrayOfTables, desired: &ArrayOfTables) {
    let mut existing: Vec<Option<Table>> = target
        .iter_mut()
        .map(|table| Some(std::mem::take(table)))
        .collect();
    target.clear();
    let old_tables: Vec<&Table> = old.iter().collect();
    let desired_tables: Vec<&Table> = desired.iter().collect();
    let old_like: Vec<&dyn TableLike> = old_tables
        .iter()
        .map(|table| *table as &dyn TableLike)
        .collect();
    let desired_like: Vec<&dyn TableLike> = desired_tables
        .iter()
        .map(|table| *table as &dyn TableLike)
        .collect();
    let pairs = pair_table_entries(&old_like, &desired_like);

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

/// Pair desired table entries with existing entries by stable `name` identity,
/// same-index rename, then unnamed/index fallback.
fn pair_table_entries(
    old_tables: &[&dyn TableLike],
    desired_tables: &[&dyn TableLike],
) -> Vec<Option<usize>> {
    let old_identities: Vec<Option<&str>> = old_tables
        .iter()
        .map(|table| table_identity(*table))
        .collect();
    let mut used = vec![false; old_tables.len()];
    let mut pairs: Vec<Option<usize>> = vec![None; desired_tables.len()];
    let mut named_old: HashMap<&str, VecDeque<usize>> = HashMap::new();
    let mut unnamed_old: VecDeque<usize> = VecDeque::new();
    for (index, identity) in old_identities.iter().copied().enumerate() {
        match identity {
            Some(name) => named_old.entry(name).or_default().push_back(index),
            None => unnamed_old.push_back(index),
        }
    }

    for (desired_index, desired_table) in desired_tables.iter().enumerate() {
        let Some(name) = table_identity(*desired_table) else {
            continue;
        };
        if let Some(old_index) = named_old.get_mut(name).and_then(VecDeque::pop_front) {
            used[old_index] = true;
            pairs[desired_index] = Some(old_index);
        }
    }

    for (desired_index, desired_table) in desired_tables.iter().enumerate() {
        if pairs[desired_index].is_some() || table_identity(*desired_table).is_none() {
            continue;
        }
        if desired_index < old_tables.len() && !used[desired_index] {
            used[desired_index] = true;
            pairs[desired_index] = Some(desired_index);
        }
    }

    let mut next_old = 0;
    for (desired_index, desired_table) in desired_tables.iter().enumerate() {
        if pairs[desired_index].is_some() || table_identity(*desired_table).is_none() {
            continue;
        }
        while next_old < old_tables.len() && used[next_old] {
            next_old += 1;
        }
        if next_old >= old_tables.len() {
            continue;
        }
        used[next_old] = true;
        pairs[desired_index] = Some(next_old);
        next_old += 1;
    }

    for (desired_index, desired_table) in desired_tables.iter().enumerate() {
        if pairs[desired_index].is_some() {
            continue;
        }
        let identity = table_identity(*desired_table);
        let preferred = match identity {
            Some(name) => named_old.get_mut(name).and_then(|queue| {
                while queue.front().is_some_and(|index| used[*index]) {
                    queue.pop_front();
                }
                queue.pop_front()
            }),
            None => {
                if desired_index < old_identities.len()
                    && !used[desired_index]
                    && old_identities[desired_index].is_none()
                {
                    Some(desired_index)
                } else {
                    while unnamed_old.front().is_some_and(|index| used[*index]) {
                        unnamed_old.pop_front();
                    }
                    unnamed_old.pop_front()
                }
            }
        };
        if let Some(old_index) = preferred {
            used[old_index] = true;
            pairs[desired_index] = Some(old_index);
        }
    }
    pairs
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

fn table_identity(table: &dyn TableLike) -> Option<&str> {
    table
        .get("name")
        .and_then(Item::as_value)
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
}

fn items_equal(left: &Item, right: &Item) -> bool {
    if let (Some(left_table), Some(right_table)) = (left.as_table_like(), right.as_table_like()) {
        return tables_equal(left_table, right_table);
    }
    match (left, right) {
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

fn tables_equal(left: &dyn TableLike, right: &dyn TableLike) -> bool {
    left.len() == right.len()
        && left.iter().all(|(key, left_item)| {
            right
                .get(key)
                .is_some_and(|right_item| items_equal(left_item, right_item))
        })
}

fn replace_item(target: &mut Item, desired: &Item) {
    if let Some(old_value) = target.as_value()
        && let Some(mut new_value) = item_value(desired)
    {
        *new_value.decor_mut() = old_value.decor().clone();
        *target = Item::Value(new_value);
    } else {
        *target = desired.clone();
    }
}
