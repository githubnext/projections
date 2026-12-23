//! Class constants route files write (`Uuid::REGEX`), read from the class's own file in the repository when it
//! declares them as literals: the file the application's `composer.json` PSR-4 autoload maps the class to. Nothing is
//! run, and a constant that isn't a literal there has no value.

use super::*;

impl Router<'_> {
    /// The literal value of the constant `name` of the class written `class` in `env`, when the class's file declares
    /// it as one.
    pub(super) fn class_constant(&self, env: &Env, class: &str, name: &str) -> Option<Literal> {
        if matches!(class.to_ascii_lowercase().as_str(), "self" | "static" | "parent") {
            return None;
        }
        let class = env.names.resolve(class);
        let key = format!("{class}::{name}");
        if let Some(found) = self.constants.borrow().get(&key) {
            return found.clone();
        }
        let found = self
            .class_files(&class)
            .iter()
            .find_map(|path| self.declared_constant(path, &class, name));
        self.constants.borrow_mut().insert(key, found.clone());
        found
    }

    /// The files the application's PSR-4 autoload maps `class` to, the longest namespace prefix first.
    fn class_files(&self, class: &str) -> Vec<String> {
        let autoload = self.autoload.get_or_init(|| self.read_autoload());
        autoload
            .iter()
            .filter_map(|(prefix, directories)| Some((class.strip_prefix(prefix.as_str())?, directories)))
            .flat_map(|(rest, directories)| {
                // A namespace's segments are the directories under the prefix's.
                let file = format!("{}.php", rest.split('\\').collect::<Vec<_>>().join("/"));
                directories
                    .iter()
                    .filter_map(move |directory| normalize(&format!("{}{directory}/{file}", self.root)))
            })
            .collect()
    }

    /// The application's `composer.json` `autoload.psr-4` prefixes and their directories, the longest prefix first.
    fn read_autoload(&self) -> Vec<(String, Vec<String>)> {
        let Some(manifest) = self.source(&format!("{}composer.json", self.root)) else {
            return Vec::new();
        };
        let Ok(manifest) = serde_json::from_str::<serde_json::Value>(projections_extractor_sdk::without_bom(&manifest)) else {
            return Vec::new();
        };
        let Some(mapping) = manifest["autoload"]["psr-4"].as_object() else {
            return Vec::new();
        };
        let mut autoload: Vec<(String, Vec<String>)> = mapping
            .iter()
            .map(|(prefix, directories)| {
                let directories = match directories {
                    serde_json::Value::Array(items) => items.iter().filter_map(serde_json::Value::as_str).collect(),
                    other => other.as_str().into_iter().collect::<Vec<_>>(),
                };
                let directories = directories.iter().map(|directory| directory.trim_end_matches('/').to_owned());
                (prefix.trim_start_matches('\\').to_owned(), directories.collect())
            })
            .collect();
        autoload.sort_by_key(|(prefix, _)| std::cmp::Reverse(prefix.len()));
        autoload
    }

    /// The literal value the file at `path` declares for `class`'s constant `name`.
    fn declared_constant(&self, path: &str, class: &str, name: &str) -> Option<Literal> {
        let source = self.source(path)?;
        let statements = parse(&source, path).ok()?;
        let names = Names::of(&statements);
        let short = projections_extractor_php_support::last_segment(class);
        let declared = statements.iter().flat_map(|statement| match &statement.kind {
            StmtKind::Namespace { body: Some(body), .. } => body.iter().collect(),
            _ => vec![statement],
        });
        let class = declared.into_iter().find_map(|statement| match &statement.kind {
            StmtKind::Class(declared) if declared.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(short)) => Some(declared),
            _ => None,
        })?;
        let value = class.members.iter().find_map(|member| match member {
            Member::Constant { name: declared, value, .. } if declared == name => Some(value),
            _ => None,
        })?;
        let variables = BTreeMap::new();
        let scope = Scope {
            names: &names,
            variables: &variables,
            directory: path.rsplit_once('/').map_or("", |(directory, _)| directory),
        };
        scope.literal(value)
    }
}
