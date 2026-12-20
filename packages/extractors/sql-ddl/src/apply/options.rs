//! A key's or index's options by column (`order`, `collation`, `opclass`, `length`), as its column list declares them.

use crate::schema::same;
use serde_json::{Map, Value};

/// One option of each column of a list, in the list's order, a column listed more than once included.
#[derive(Default)]
pub(super) struct ByColumn(Vec<(String, Option<Value>)>);

impl ByColumn {
    /// The option `value` of the next column of the list, `name`; `None` when it has none.
    pub(super) fn push(&mut self, name: &str, value: Option<Value>) {
        self.0.push((name.to_owned(), value));
    }

    /// Each column's option, by its name, in any case when `case_insensitive`: its value, or, for a column listed more
    /// than once, each occurrence's in order (null where one has none). A column with none is left out.
    pub(super) fn into_map(self, case_insensitive: bool) -> Map<String, Value> {
        let mut grouped: Vec<(String, Vec<Option<Value>>)> = Vec::new();
        for (name, value) in self.0 {
            match grouped.iter_mut().find(|(other, _)| same(other, &name, case_insensitive)) {
                Some((_, values)) => values.push(value),
                None => grouped.push((name, vec![value])),
            }
        }
        grouped
            .into_iter()
            .filter(|(_, values)| values.iter().any(Option::is_some))
            .map(|(name, mut values)| match values.len() {
                1 => (name, values.pop().flatten().unwrap_or_default()),
                _ => (name, Value::Array(values.into_iter().map(Option::unwrap_or_default).collect())),
            })
            .collect()
    }
}

/// `names`, each once, in any case when `case_insensitive`: a key on a column listed twice is a key on that column.
pub(super) fn once(names: Vec<String>, case_insensitive: bool) -> Vec<String> {
    let mut unique: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        if !unique.iter().any(|other| same(other, &name, case_insensitive)) {
            unique.push(name);
        }
    }
    unique
}
