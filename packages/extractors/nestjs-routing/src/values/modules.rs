//! Where a module specifier leads: a relative path, or one the nearest `tsconfig.json`'s `compilerOptions.paths` or
//! `baseUrl` maps, to a TypeScript file of the revision. A package's specifier leads nowhere: its files aren't read.

use super::Values;
use super::jsonc::jsonc;
use crate::constants::{MAX_TSCONFIG_EXTENDS, MODULE_FILES, SCRIPT_EXTENSIONS, TSCONFIG};
use crate::sources::source_file;
use serde_json::Value;
use std::rc::Rc;

/// What a tsconfig maps module specifiers to, project-relative.
#[derive(Clone, Debug, Default)]
pub(super) struct Mapping {
    /// Each `compilerOptions.paths` pattern (`@app/*`) and its targets; `None` when no tsconfig in the chain sets it.
    paths: Option<Vec<(String, Vec<String>)>>,
    base_url: Option<String>,
}

impl Mapping {
    /// It with each option a later base of an `extends` list sets in place of its own, as TypeScript inherits them.
    fn then(self, later: Mapping) -> Mapping {
        Mapping {
            paths: later.paths.or(self.paths),
            base_url: later.base_url.or(self.base_url),
        }
    }
}

impl Values<'_> {
    /// The file the module specifier `specifier` in `file` names: a relative one, else one its tsconfig's
    /// `compilerOptions.paths` (the longest matching prefix first) or `baseUrl` maps. A package's isn't read.
    pub(super) fn resolve(&mut self, file: &str, specifier: &str) -> Option<String> {
        let directory = parent(file);
        if [".", ".."].contains(&specifier) || specifier.starts_with("./") || specifier.starts_with("../") {
            return self.source(&join(directory, specifier)?);
        }
        let mapping = self.mapping(directory)?;
        let mut matched: Vec<(usize, &str, &[String])> = mapping
            .paths
            .iter()
            .flatten()
            .filter_map(|(pattern, targets)| {
                let star = match pattern.split_once('*') {
                    None => (pattern == specifier).then_some(""),
                    Some((before, after)) if specifier.len() >= before.len() + after.len() => {
                        specifier.strip_prefix(before)?.strip_suffix(after)
                    }
                    Some(_) => None,
                }?;
                Some((pattern.find('*').unwrap_or(pattern.len()), star, targets.as_slice()))
            })
            .collect();
        matched.sort_by_key(|(prefix, ..)| std::cmp::Reverse(*prefix));
        let candidates: Vec<String> = matched
            .iter()
            .flat_map(|(_, star, targets)| targets.iter().map(move |target| target.replacen('*', star, 1)))
            .chain(mapping.base_url.iter().filter_map(|base| join(base, specifier)))
            .collect();
        candidates.iter().find_map(|candidate| self.source(candidate))
    }

    /// The TypeScript source file `base` names, as a module specifier's path: itself, its `.ts` for a `.js` path, or
    /// with one of [`MODULE_FILES`] added.
    fn source(&self, base: &str) -> Option<String> {
        let listed = |path: &str| self.listed.contains(path) && source_file(path);
        if listed(base) {
            return Some(base.to_owned());
        }
        let scripts = SCRIPT_EXTENSIONS
            .iter()
            .filter_map(|(script, typescript)| base.strip_suffix(script).map(|stem| format!("{stem}{typescript}")));
        let added = MODULE_FILES.iter().map(|suffix| format!("{base}{suffix}"));
        scripts.chain(added).find(|candidate| listed(candidate))
    }

    /// The mapping of the tsconfig nearest `directory`, in it or a directory above it.
    fn mapping(&mut self, directory: &str) -> Option<Rc<Mapping>> {
        if let Some(mapping) = self.mappings.get(directory) {
            return mapping.clone();
        }
        let path = if directory.is_empty() {
            TSCONFIG.to_owned()
        } else {
            format!("{directory}/{TSCONFIG}")
        };
        let mapping = if self.listed.contains(path.as_str()) {
            Some(Rc::new(self.tsconfig(&path, 0).unwrap_or_default()))
        } else if directory.is_empty() {
            None
        } else {
            self.mapping(parent(directory))
        };
        self.mappings.insert(directory.to_owned(), mapping.clone());
        mapping
    }

    /// The `paths` and `baseUrl` the tsconfig at `path` sets or inherits through the `extends` within the repository.
    fn tsconfig(&self, path: &str, depth: usize) -> Option<Mapping> {
        let value = jsonc(&self.cx.read_source(path).ok()?)?;
        let directory = parent(path);
        let mut mapping = Mapping::default();
        let extends = match &value["extends"] {
            Value::String(base) => vec![base.as_str()],
            Value::Array(bases) => bases.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        // A base outside the repository (a package's shared tsconfig) maps nothing of its own.
        for base in extends
            .into_iter()
            .filter(|base| base.starts_with('.') && depth < MAX_TSCONFIG_EXTENDS)
        {
            let Some(mut file) = join(directory, base) else {
                continue;
            };
            if !file.ends_with(".json") {
                file.push_str(".json");
            }
            if let Some(inherited) = self.tsconfig(&file, depth + 1) {
                mapping = mapping.then(inherited);
            }
        }
        let options = &value["compilerOptions"];
        if let Some(base_url) = options["baseUrl"].as_str() {
            mapping.base_url = join(directory, base_url);
        }
        if let Some(paths) = options["paths"].as_object() {
            // Targets are relative to `baseUrl`, else to the tsconfig that sets them.
            let base = mapping.base_url.clone().unwrap_or_else(|| directory.to_owned());
            let paths = paths.iter().map(|(pattern, targets)| {
                let targets = targets.as_array().into_iter().flatten().filter_map(Value::as_str);
                (pattern.clone(), targets.filter_map(|target| join(&base, target)).collect())
            });
            mapping.paths = Some(paths.collect());
        }
        Some(mapping)
    }
}

/// The directory of a project-relative path: `""` for the project's own files.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(directory, _)| directory)
}

/// `relative` joined to `directory`, `.` and `..` resolved; `None` when it leaves the project.
fn join(directory: &str, relative: &str) -> Option<String> {
    if relative.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = directory.split('/').filter(|part| !part.is_empty()).collect();
    for part in relative.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}
