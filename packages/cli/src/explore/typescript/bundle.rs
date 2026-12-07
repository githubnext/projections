//! Declaration bundles (one `.d.ts` of `declare module "pkg/sub"` blocks, as dts-buddy writes) among a package's
//! subpath targets: a subpath its bundle declares no module for has no API there.

use std::path::Path;

use super::entries::Export;

/// A `declare module "name"` block's name.
static DECLARED_MODULE: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| regex::Regex::new(r#"(?m)^\s*declare\s+module\s+['"]([^'"]+)['"]"#).ok());

/// The text at a declaration file's top level, outside every block (`declare module`, `declare namespace`,
/// `declare global`), comment and string, whose braces and slashes are no part of its structure: what makes it a
/// module or a script. A string is left as an empty one.
fn top_level(text: &str) -> String {
    let mut outside = String::new();
    let mut depth = 0usize;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '/' if characters.peek() == Some(&'/') => {
                for next in characters.by_ref() {
                    if next == '\n' {
                        if depth == 0 {
                            outside.push('\n');
                        }
                        break;
                    }
                }
            }
            '/' if characters.peek() == Some(&'*') => {
                characters.next();
                let mut previous = ' ';
                for next in characters.by_ref() {
                    if previous == '*' && next == '/' {
                        break;
                    }
                    previous = next;
                }
            }
            '"' | '\'' | '`' => {
                while let Some(next) = characters.next() {
                    if next == '\\' {
                        characters.next();
                    } else if next == character {
                        break;
                    }
                }
                if depth == 0 {
                    outside.push_str("\"\"");
                }
            }
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                // What follows a block at the top level starts a statement of its own, as a new line would.
                if depth == 0 {
                    outside.push('\n');
                }
            }
            _ if depth == 0 => outside.push(character),
            _ => {}
        }
    }
    outside
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_level_leaves_out_blocks_comments_and_strings() {
        let module = regex::Regex::new(r"(?m)^\s*(?:import|export)\b").unwrap();
        let exports = |text: &str| module.is_match(&top_level(text));
        // A namespace's members are exported within it; a bundle's modules export theirs.
        assert!(!exports(
            "declare module 'kit' {\n  export const kit: number;\n}\ndeclare namespace App {\n  export interface Locals {}\n}\n"
        ));
        // A brace in a string, or a `//` in a URL, is no part of the structure.
        assert!(exports(
            "declare const OpenBrace: \"{\";\nexport interface Node {}\ndeclare module 'kit' {\n  interface Extra {}\n}\n"
        ));
        assert!(exports(
            "declare const site: 'https://example.com';\nexport interface Node {}\ndeclare module 'kit' {}\n"
        ));
        // An export after a block on the same line is at the top level.
        assert!(exports("declare module 'kit' { interface Extra {} } export interface Public {}\n"));
        assert!(!exports(
            "/* export { kit } */\n// export const kit = 1;\ndeclare module 'kit' {\n  export const kit: `${string}}`;\n}\n"
        ));
    }
}
