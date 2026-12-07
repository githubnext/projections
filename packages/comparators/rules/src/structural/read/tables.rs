//! Reading tables, whose rows must not overlap, and lookups into them.

use super::*;

impl Reader<'_> {
    pub(super) fn table(&mut self, name: &str, value: &Value, path: &str) -> Option<Table> {
        let fields = self
            .mapping(value, &["description", "key", "precedence", "columns", "rows"], path)?
            .clone();
        self.text(fields.get("description"), &format!("{path}/description"), "a description");
        let key = self.field_path(fields.get("key"), &format!("{path}/key"));
        let first = match fields.get("precedence") {
            None => false,
            Some(Value::String(text)) if text == "first" => true,
            Some(_) => {
                self.error(&format!("{path}/precedence"), "Expected `first`");
                false
            }
        };
        let columns = self.string_list(fields.get("columns"), &format!("{path}/columns"));
        for (index, column) in columns.iter().enumerate() {
            if column == "key" || columns[..index].contains(column) {
                self.error(
                    &format!("{path}/columns/{index}"),
                    &format!("Column `{column}` is reserved or repeated"),
                );
            }
        }
        let mut rows: Vec<(Row, String)> = Vec::new();
        match fields.get("rows") {
            Some(Value::Array(items)) => {
                for (index, item) in items.iter().enumerate() {
                    let at = format!("{path}/rows/{index}");
                    let mut allowed: Vec<&str> = vec!["key"];
                    allowed.extend(columns.iter().map(String::as_str));
                    let Some(row) = self.mapping(item, &allowed, &at).cloned() else {
                        continue;
                    };
                    let Some(text) = self.text(row.get("key"), &format!("{at}/key"), "a row key") else {
                        continue;
                    };
                    let Some(glob) = self.glob(&text, &format!("{at}/key")) else {
                        continue;
                    };
                    let mut cells = BTreeMap::new();
                    for column in &columns {
                        let values = match row.get(column) {
                            None => Vec::new(),
                            Some(Value::Array(items)) if items.is_empty() => Vec::new(),
                            Some(value) => self.globs(value, &pointer(&at, column)).unwrap_or_default(),
                        };
                        cells.insert(column.clone(), values);
                    }
                    rows.push((Row { key: glob, columns: cells }, at));
                }
            }
            Some(_) => self.error(&format!("{path}/rows"), "Expected a list of rows"),
            None => self.error(path, "Missing rows"),
        }
        for later in 0..rows.len() {
            for earlier in 0..later {
                let (a, b) = (&rows[earlier].0.key, &rows[later].0.key);
                if first && a.covers(b) {
                    self.error(
                        &format!("{}/key", rows[later].1),
                        &format!(
                            "Row `{}` can never apply: the earlier row `{}` covers every value it matches",
                            b.text, a.text
                        ),
                    );
                } else if !first && a.overlaps(b) {
                    self.error(
                        &format!("{}/key", rows[later].1),
                        &format!(
                            "Row `{}` overlaps the earlier row `{}`; make them disjoint, or declare `precedence: first` so the first matching row applies",
                            b.text, a.text
                        ),
                    );
                }
            }
        }
        Some(Table {
            name: name.to_owned(),
            key: key?,
            columns,
            rows: rows.into_iter().map(|(row, _)| row).collect(),
        })
    }

    pub(super) fn lookup(&mut self, fields: &serde_json::Map<String, Value>, path: &str) -> Option<Lookup> {
        let value = Value::Object(fields.clone());
        let fields = self.mapping(&value, &["table", "columns", "missing"], path)?.clone();
        let table = self.text(fields.get("table"), &format!("{path}/table"), "a table")?;
        let Some(declared) = self.tables.iter().find(|known| known.name == table) else {
            let names: BTreeSet<String> = self.tables.iter().map(|known| known.name.clone()).collect();
            let known = list(&names);
            self.error(
                &format!("{path}/table"),
                &format!("Unknown table `{table}`; the file declares {known}"),
            );
            return None;
        };
        let declared_columns = declared.columns.clone();
        let columns = match fields.get("columns") {
            Some(Value::Array(items)) if !items.is_empty() => self.string_list(fields.get("columns"), &format!("{path}/columns")),
            _ => {
                self.error(&format!("{path}/columns"), "Expected a non-empty list of the table's columns");
                Vec::new()
            }
        };
        for (index, column) in columns.iter().enumerate() {
            if !declared_columns.contains(column) {
                self.error(
                    &format!("{path}/columns/{index}"),
                    &format!("Table `{table}` has no column `{column}`; it has {}", declared_columns.join(", ")),
                );
            }
        }
        let missing = match fields.get("missing").and_then(Value::as_str) {
            Some("violation") => Missing::Violation,
            Some("skip") => Missing::Skip,
            _ => {
                self.error(
                    &format!("{path}/missing"),
                    "Say what an entity with no row means: `missing: violation` or `missing: skip`",
                );
                return None;
            }
        };
        Some(Lookup { table, columns, missing })
    }
}
