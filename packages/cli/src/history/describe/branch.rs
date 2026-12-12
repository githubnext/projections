//! What Branch changes adds up to: where it starts and how many commits `HEAD` is ahead of that.

use super::{
    Facts,
    choices::Pair,
    names::{Names, changes, short_ref},
    sides::counted,
};

/// How many commits `HEAD` is ahead of Branch changes' Before: the merge base's count, or a held pair's own.
pub(super) fn branch_ahead(facts: &Facts, pair: Option<&Pair>) -> Option<u64> {
    match pair.and_then(|pair| pair.before.as_deref()) {
        Some(before) if Some(before) != facts.state.merge_base.as_deref() => super::count(facts.runner, &facts.root, before, "HEAD"),
        _ => facts.ahead,
    }
}

/// What `HEAD` adds on a branch: `3 commits + 1 uncommitted`, `1 commit`, `2 uncommitted`, or `no changes`.
pub(super) fn branch_detail(facts: &Facts, ahead: Option<u64>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(ahead) = ahead.filter(|ahead| *ahead > 0) {
        parts.push(counted(i64::try_from(ahead).unwrap_or(i64::MAX), "commit"));
    }
    if facts.state.dirty {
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
pub(super) fn branch_before(facts: &Facts, pair: Option<&Pair>, names: Names) -> String {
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
