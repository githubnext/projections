//! Declaration bundles (one `.d.ts` of `declare module "pkg/sub"` blocks, as dts-buddy writes) among a package's
//! subpath targets: a subpath its bundle declares no module for has no API there.

use std::path::Path;

use super::entries::Export;

/// A `declare module "name"` block's name.
static DECLARED_MODULE: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| regex::Regex::new(r#"(?m)^\s*declare\s+module\s+['"]([^'"]+)['"]"#).ok());

/// The text at a declaration file's top level, outside every block (`declare module`, `declare namespace`,
/// `declare global`) and comment: what makes it a module or a script.
fn top_level(text: &str) -> String {
    let text = COMMENTS
        .as_ref()
        .map_or_else(|| text.to_owned(), |pattern| pattern.replace_all(text, "").into_owned());
    let mut outside = String::new();
    let mut depth = 0usize;
    for character in text.chars() {
        match character {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => outside.push(character),
            _ => {}
        }
    }
    outside
}

/// Block and line comments.
static COMMENTS: std::sync::LazyLock<Option<regex::Regex>> = std::sync::LazyLock::new(|| regex::Regex::new(r"(?s)/\*.*?\*/|//[^\n]*").ok());

/// Whether a subpath's types are a bundle of its package's ambient module declarations (`declare module "pkg/sub"`,
/// as dts-buddy writes) that declares no module for the subpath: the extractor finds no API for it there, so the
/// proposal leaves it out. A types-only subpath the bundle doesn't declare is one the package's types don't describe.
/// A declaration file that is a module (it imports or exports at its top level) exports its own API, whatever modules
/// it augments, so it is no bundle.
pub(super) fn undeclared(project: &Path, name: &str, export: &Export, module: Option<&regex::Regex>) -> bool {
    let (Some(pattern), Some(module)) = (DECLARED_MODULE.as_ref(), module) else {
        return false;
    };
    let own = |module: &str| module == name || module.strip_prefix(name).is_some_and(|rest| rest.starts_with('/'));
    let specifier = format!("{name}{}", export.subpath.strip_prefix('.').unwrap_or(&export.subpath));
    !name.is_empty()
        && export.targets.iter().all(|target| {
            let Ok(text) = std::fs::read_to_string(project.join(target)) else {
                return false;
            };
            if module.is_match(&top_level(&text)) {
                return false;
            }
            let declared: Vec<&str> = pattern
                .captures_iter(&text)
                .filter_map(|found| found.get(1))
                .map(|found| found.as_str())
                .collect();
            declared.iter().any(|module| own(module)) && !declared.contains(&specifier.as_str())
        })
}
