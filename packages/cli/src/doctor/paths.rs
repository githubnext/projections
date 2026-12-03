//! `projections doctor`'s check of the paths the repository tracks: whether
//! this platform can materialize each as named.

use super::item;
use crate::runtime::Runner;
use serde_json::Value;

/// Tracked paths this platform can't materialize, named: unsafe ones fail
/// every projection of a revision that holds them; names it can't write are
/// skipped, so projections that read them miss them. Nothing when all can be,
/// and a warning when they can't be checked.
pub(super) fn items(runner: &Runner) -> Vec<Value> {
    let paths = match runner.unmaterializable_paths() {
        Ok(paths) => paths,
        Err(error) => {
            return vec![item(
                "warn",
                "Repository paths",
                format!("Couldn't check which tracked paths this platform can materialize: {error:#}"),
            )];
        }
    };
    let mut items = Vec::new();
    if !paths.refused.is_empty() {
        items.push(item(
            "fail",
            "Repository paths",
            format!(
                "Projections refuses to materialize {}, so every projection of a revision that tracks {} fails: {}",
                plural(paths.refused.len(), "unsafe path"),
                if paths.refused.len() == 1 { "it" } else { "one" },
                named(&paths.refused)
            ),
        ));
    }
    if !paths.skipped.is_empty() {
        let them = if paths.skipped.len() == 1 { "it" } else { "them" };
        items.push(item(
            "warn",
            "Repository paths",
            format!(
                "{} can't be written on this platform, so Projections skips {them}, and a projection that reads {them} misses {them} or fails. Rename {them} to use {them} here: {}",
                plural(paths.skipped.len(), "tracked path"),
                named(&paths.skipped)
            ),
        ));
    }
    items
}

fn plural(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

/// At most this many paths are named in one item.
const MAX_NAMED_PATHS: usize = 20;

fn named(paths: &[String]) -> String {
    let mut named = paths.iter().take(MAX_NAMED_PATHS).cloned().collect::<Vec<_>>().join(", ");
    if paths.len() > MAX_NAMED_PATHS {
        named.push_str(&format!(" and {} more", paths.len() - MAX_NAMED_PATHS));
    }
    named
}
