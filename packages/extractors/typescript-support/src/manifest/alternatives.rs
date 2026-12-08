//! The files an export target may name, in the order the extractor tries them (`alternatives` in `outputs.ts`): the
//! target, then each rewrite of its suffix (its same-stem source, the source of a declaration, its declarations), then,
//! for a target without an extension, a module's files. The rewrites and extensions are `rules.json`'s.

use super::exports::extension;
use super::rules::rules;

/// The files `target` may be, in order. Some may repeat (a rewrite that matched no suffix is the target itself).
pub fn alternatives(target: &str) -> Vec<String> {
    let table = &rules().alternatives;
    let rewritten = table.rewrites.iter().map(|rewrite| {
        rewrite
            .iter()
            .find_map(|(suffix, replacement)| target.strip_suffix(suffix.as_str()).map(|stem| format!("{stem}{replacement}")))
            .unwrap_or_else(|| target.to_owned())
    });
    let modules = extension(target)
        .is_none()
        .then(|| {
            table
                .extensionless
                .iter()
                .flat_map(|added| [format!("{target}{added}"), within(target, &format!("{}{added}", table.index))])
        })
        .into_iter()
        .flatten();
    std::iter::once(target.to_owned()).chain(rewritten).chain(modules).collect()
}

/// `name` in the directory `directory`, `/`-separated, as Node's `path.join` writes it: just `name` for the empty
/// directory (the project's root), never a leading `/`.
fn within(directory: &str, name: &str) -> String {
    match directory.trim_end_matches('/') {
        "" => name.to_owned(),
        directory => format!("{directory}/{name}"),
    }
}
