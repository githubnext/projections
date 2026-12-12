//! The humans-first rule: which changes a projection's sample takes, of those it samples from.
//!
//! A sample exists to find what a projection would show a reviewer, and bot changes ([`super::bots`]) are the ones its
//! signal already counts for less ([`super::signal`]). Spread evenly over every change, a sample spends its slots on
//! them as often as on people's: where Dependabot makes most of the changes that touch a schema, the one person's
//! change that reshaped it can be left out, and a release bot's version bumps each cost a full extraction though they
//! rarely change what a projection shows. So a sample takes people's changes first, spread across them when there are
//! more than it takes. Bot changes fill only the slots people's leave, spread across theirs, so a projection that only
//! bots change, as a dependency projection may be, still samples theirs.

use super::spread;
use std::collections::BTreeSet;

/// Up to `most` of `changes` (each with whether a bot made it), in their order: every change a person made, or `most`
/// of them spread across them when there are more; then, for the slots left, bot changes spread across theirs.
pub(super) fn humans_first<T>(changes: Vec<(T, bool)>, most: usize) -> Vec<T> {
    let (bots, people): (Vec<usize>, Vec<usize>) = (0..changes.len()).partition(|index| changes[*index].1);
    let mut picked = up_to(people, most);
    picked.extend(up_to(bots, most.saturating_sub(picked.len())));
    let picked: BTreeSet<usize> = picked.into_iter().collect();
    changes
        .into_iter()
        .enumerate()
        .filter(|(index, _)| picked.contains(index))
        .map(|(_, (change, _))| change)
        .collect()
}

/// `most` of `indices` spread across them ([`spread`]), and none for no slots: `spread` always takes one.
fn up_to(indices: Vec<usize>, most: usize) -> Vec<usize> {
    if most == 0 || indices.is_empty() {
        return Vec::new();
    }
    spread(indices, most)
}

#[cfg(test)]
mod tests {
    use super::humans_first;

    /// Changes 0 to `count - 1`, newest first, made by bots where `bot` says.
    fn changes(count: usize, bot: impl Fn(usize) -> bool) -> Vec<(usize, bool)> {
        (0..count).map(|index| (index, bot(index))).collect()
    }

    #[test]
    fn people_s_changes_are_sampled_before_bots() {
        // 16 of 20 by bots, as on a repository where Dependabot bumps shared build files: 4 slots take all 4 people's.
        let mixed = changes(20, |index| index % 5 != 2);
        assert_eq!(humans_first(mixed.clone(), 4), [2, 7, 12, 17]);
        // More people's changes than slots: spread across theirs, newest and oldest, and no bot's.
        assert_eq!(humans_first(changes(10, |index| index >= 6), 2), [0, 5]);
    }

    #[test]
    fn bots_changes_fill_the_slots_people_s_leave() {
        // 4 people's and 2 of the 16 bots', spread across theirs, in the changes' order.
        let mixed = changes(20, |index| index % 5 != 2);
        assert_eq!(humans_first(mixed.clone(), 6), [0, 2, 7, 12, 17, 19]);
        // Room for everything, everything.
        assert_eq!(humans_first(mixed, 20), (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn a_projection_only_bots_change_still_samples_theirs() {
        assert_eq!(humans_first(changes(10, |_| true), 2), [0, 9]);
        assert_eq!(humans_first(changes(0, |_| true), 2), Vec::<usize>::new());
    }
}
