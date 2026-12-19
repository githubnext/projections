use super::Integrity;
use crate::model::{Collection, Status};
use crate::{Failure, fail, utf16_cmp};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// A comparison's groups being checked: each a set of two or more changes
/// whose status changed, of one collection and one status, and each change in
/// at most one group.
pub(crate) struct Grouping<'i> {
    /// Each change's collection and status, by its ID.
    changes: HashMap<&'i str, (Collection, Status)>,
    ids: HashSet<String>,
    grouped: HashSet<String>,
}

impl Integrity<'_> {
    pub(crate) fn grouping(&self) -> Grouping<'_> {
        Grouping {
            changes: self
                .claimed
                .iter()
                .map(|(change, _)| (change.id.as_str(), (change.collection, change.status)))
                .collect(),
            ids: HashSet::new(),
            grouped: HashSet::new(),
        }
    }
}

impl Grouping<'_> {
    /// Records a group's ID, at `path`: unique among the groups.
    pub(crate) fn id(&mut self, id: &str, path: &str) -> Result<(), Failure> {
        if !self.ids.insert(id.to_owned()) {
            return Err(fail("duplicate-group", path, "Group IDs are unique"));
        }
        Ok(())
    }

    /// Records a group's members, at `path`, each at `member(position)`.
    pub(crate) fn members(&mut self, members: &[&str], path: &str, member: impl Fn(usize) -> String) -> Result<(), Failure> {
        if members.len() < 2 {
            return Err(fail("invalid-group", path, "A group has at least two changes"));
        }
        let mut shared = None;
        for (position, id) in members.iter().enumerate() {
            let path = member(position);
            if position > 0 && utf16_cmp(members[position - 1], id) != Ordering::Less {
                return Err(fail("invalid-group", &path, "Group members are unique and sorted"));
            }
            let Some(&(collection, status)) = self.changes.get(id) else {
                return Err(fail("unknown-change", &path, "Group references an unknown change"));
            };
            if status == Status::Unchanged {
                return Err(fail(
                    "unchanged-in-group",
                    &path,
                    "Only a change whose status changed belongs to a group",
                ));
            }
            if *shared.get_or_insert((collection, status)) != (collection, status) {
                return Err(fail("mixed-group", &path, "A group's changes share their collection and status"));
            }
            if !self.grouped.insert((*id).to_owned()) {
                return Err(fail("group-coverage", &path, "A change belongs to at most one group"));
            }
        }
        Ok(())
    }
}
