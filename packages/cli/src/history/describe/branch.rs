//! What Branch changes adds up to: where it starts, where it ends and what changes it includes.

use super::{
    Facts,
    choices::Pair,
    names::{Names, YOUR_FILES, changes, ref_label, short_ref},
    sides::counted,
};
use crate::history::WORKING_TREE;

/// The branch comparison's size, including uncommitted files only if it shows the working tree.
pub(super) fn branch_detail(facts: &Facts, pair: Option<&Pair>, commits: Option<u64>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(ahead) = commits.filter(|ahead| *ahead > 0) {
        parts.push(counted(i64::try_from(ahead).unwrap_or(i64::MAX), "commit"));
    }
    if facts.state.dirty && pair.is_none_or(|pair| pair.after == WORKING_TREE) {
        parts.push(match changes(facts) {
            0 => "uncommitted".to_owned(),
            count => format!("{count} uncommitted"),
        });
    }
    if parts.is_empty() {
        "no changes".to_owned()
    } else {
        parts.join(" + ")
    }
}

/// Where Branch changes starts: the default branch while Before is still its tip, else the merge base by its short
/// commit, so the detail doesn't read as a comparison with the default branch as it is today; a held pair's Before
/// that is neither, as its side is named.
fn branch_before(facts: &Facts, pair: Option<&Pair>, names: Names) -> String {
    let default = facts.state.default_branch.as_deref().unwrap_or("the default branch");
    let Some(before) = pair.and_then(|pair| pair.before.as_deref()) else {
        return default.to_owned();
    };
    if facts.base_commit.as_deref().is_none_or(|tip| tip == before) {
        return default.to_owned();
    }
    if Some(before) == facts.state.merge_base.as_deref() {
        return format!("merge base with {default} ({})", short_ref(before));
    }
    names.and_then(|(named, _)| named).map_or_else(|| short_ref(before), str::to_owned)
}

/// The two sides Branch changes shows, including a named revision when After is held at a commit.
pub(super) fn branch_span(facts: &Facts, pair: Option<&Pair>, names: Names) -> String {
    let before = branch_before(facts, pair, names);
    let after = match pair.filter(|pair| pair.after != WORKING_TREE) {
        Some(pair) => names.map_or_else(|| ref_label(&pair.after), |(_, after)| after.to_owned()),
        None => YOUR_FILES.to_owned(),
    };
    format!("{before} → {after}")
}
