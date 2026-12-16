//! Reading the values every construct is made of: text, globs, field paths and CEL.

use super::*;

impl Reader<'_> {
    pub(super) fn error(&mut self, path: &str, message: &str) {
        self.errors.extend(self.source.invalid(path, message));
    }

    pub(super) fn mapping<'v>(&mut self, value: &'v Value, allowed: &[&str], path: &str) -> Option<&'v serde_json::Map<String, Value>> {
        let Some(fields) = value.as_object() else {
            self.error(path, "Expected a mapping");
            return None;
        };
        for key in fields.keys() {
            if !allowed.contains(&key.as_str()) {
                self.error(
                    &pointer(path, key),
                    &format!("Unknown field `{key}`; expected one of {}", allowed.join(", ")),
                );
            }
        }
        Some(fields)
    }

    pub(super) fn text(&mut self, value: Option<&Value>, path: &str, what: &str) -> Option<String> {
        match value {
            Some(Value::String(text)) if !text.trim().is_empty() => Some(text.clone()),
            Some(Value::String(_)) => {
                self.error(path, &format!("{what} may not be empty"));
                None
            }
            Some(_) => {
                self.error(path, &format!("Expected {what} as a string"));
                None
            }
            None => {
                self.error(path, &format!("Missing {what}"));
                None
            }
        }
    }

    pub(super) fn strings(&mut self, value: &Value, path: &str) -> Option<Vec<String>> {
        match value {
            Value::String(text) => Some(vec![text.clone()]),
            Value::Array(items) if !items.is_empty() => {
                let mut out = Vec::new();
                for (index, item) in items.iter().enumerate() {
                    match item.as_str() {
                        Some(text) => out.push(text.to_owned()),
                        None => self.error(&format!("{path}/{index}"), "Expected a string"),
                    }
                }
                Some(out)
            }
            _ => {
                self.error(path, "Expected a string or a non-empty list of strings");
                None
            }
        }
    }

    pub(super) fn string_list(&mut self, value: Option<&Value>, path: &str) -> Vec<String> {
        match value {
            None => Vec::new(),
            Some(Value::Array(items)) => items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| match item.as_str() {
                    Some(text) => Some(text.to_owned()),
                    None => {
                        self.error(&format!("{path}/{index}"), "Expected a string");
                        None
                    }
                })
                .collect(),
            Some(_) => {
                self.error(path, "Expected a list of strings");
                Vec::new()
            }
        }
    }

    pub(super) fn glob(&mut self, text: &str, path: &str) -> Option<Glob> {
        match Glob::parse(text) {
            Ok(glob) => Some(glob),
            Err(message) => {
                self.error(path, &message);
                None
            }
        }
    }

    pub(super) fn globs(&mut self, value: &Value, path: &str) -> Option<Vec<Glob>> {
        let texts = self.strings(value, path)?;
        let single = matches!(value, Value::String(_));
        Some(
            texts
                .iter()
                .enumerate()
                .filter_map(|(index, text)| {
                    let at = if single { path.to_owned() } else { format!("{path}/{index}") };
                    self.glob(text, &at)
                })
                .collect(),
        )
    }

    pub(super) fn field_path(&mut self, value: Option<&Value>, path: &str) -> Option<FieldPath> {
        let text = self.text(value, path, "a field path")?;
        match FieldPath::parse(&text) {
            Ok(field) => Some(field),
            Err(message) => {
                self.error(path, &message);
                None
            }
        }
    }

    pub(super) fn expression(&mut self, value: &Value, path: &str, variables: &[&'static str]) -> Option<Expression> {
        let Some(source) = value.as_str() else {
            self.error(path, "Expected a CEL expression");
            return None;
        };
        #[cfg(feature = "editing")]
        self.sites.push(super::Site {
            path: path.to_owned(),
            source: source.to_owned(),
            variables: variables.to_vec(),
        });
        let program = match self.env.compile(source) {
            Ok(program) => program,
            Err(error) => {
                self.error(path, &format!("The expression doesn't parse: {error}"));
                return None;
            }
        };
        for problem in check(program.expression(), variables, &self.tables) {
            self.error(path, &problem);
        }
        if !self.tokens && program.references().has_function("tokens") {
            self.error(path, NO_ESTIMATOR);
        }
        Some(Expression {
            source: source.to_owned(),
            location: self.source.location(path),
            reads_entities: {
                let references = program.references();
                ["from", "to", "path"].iter().any(|name| references.has_variable(name)) || references.has_function("entity")
            },
            program: Arc::new(program),
        })
    }

    pub(super) fn data(&mut self, value: &Value, path: &str) -> Vec<(String, DataMatch)> {
        let Some(fields) = value.as_object() else {
            self.error(path, "Expected a mapping of `data` fields");
            return Vec::new();
        };
        let mut out = Vec::new();
        for (name, expected) in fields {
            let at = pointer(path, name);
            match expected {
                Value::String(text) => {
                    if let Some(glob) = self.glob(text, &at) {
                        out.push((name.clone(), DataMatch::Glob(glob)));
                    }
                }
                Value::Number(_) | Value::Bool(_) => out.push((name.clone(), DataMatch::Exact(expected.clone()))),
                _ => self.error(&at, "Expected a string glob, a number or a Boolean"),
            }
        }
        out
    }

    pub(super) fn kinds(&mut self, value: &Value, path: &str) -> Option<Vec<String>> {
        self.strings(value, path)
    }

    pub(super) fn scalars(&mut self, value: &Value, path: &str) -> Option<Vec<Value>> {
        match value {
            Value::Array(items) if !items.is_empty() => {
                for (index, item) in items.iter().enumerate() {
                    if !matches!(item, Value::String(_) | Value::Number(_) | Value::Bool(_)) {
                        self.error(&format!("{path}/{index}"), "Expected a string, number or Boolean");
                    }
                }
                Some(items.clone())
            }
            _ => {
                self.error(path, "Expected a non-empty list of values");
                None
            }
        }
    }
}
