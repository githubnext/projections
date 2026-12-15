//! Undecided conditional compilation branches read in turn: each starts from the variables as they were before its
//! `#if` group, and after the group they are what any branch left.

use super::{Evaluator, Value, merge};
use std::collections::HashMap;

/// An undecided `#if` group being read: the branch being read, the variables before it, and those each branch read
/// so far left.
pub(super) struct Group {
    id: usize,
    branch: usize,
    /// How many of its branches have been read.
    visited: usize,
    incoming: HashMap<String, Value>,
    outgoing: Vec<HashMap<String, Value>>,
}

/// The variables after any of several paths: each what any path left it.
fn merged(paths: Vec<HashMap<String, Value>>) -> HashMap<String, Value> {
    let mut values: HashMap<String, Vec<Value>> = HashMap::new();
    for path in paths {
        for (name, value) in path {
            values.entry(name).or_default().push(value);
        }
    }
    values.into_iter().map(|(name, values)| (name, merge(values))).collect()
}

impl Evaluator<'_, '_> {
    /// Moves between the undecided conditional compilation branches of statements read in turn, at `line`: each branch
    /// of a group starts from the variables as they were before the group, and after it they are what any of its
    /// branches (or, without an `#else`, none of them) left. A variable each branch declares is then each branch's, and
    /// the next branch doesn't see the one before's.
    pub(super) fn branch(&mut self, groups: &mut Vec<Group>, line: usize) {
        let Some(conditions) = self.conditions.get(self.file) else {
            return;
        };
        let branches = if line == usize::MAX {
            Vec::new()
        } else {
            conditions.branches(line).to_vec()
        };
        // A branch with no statements (an empty `#else`) leaves the variables as they were before the group.
        let exhaustive: Vec<bool> = groups.iter().map(|group| conditions.exhaustive(group.id, group.visited)).collect();
        // Groups it is no longer in, innermost first.
        while let Some(group) = groups.last()
            && !branches.iter().any(|(id, _)| *id == group.id)
        {
            let exhaustive = exhaustive[groups.len() - 1];
            let mut group = groups.pop().expect("a group");
            group.outgoing.push(self.locals().clone());
            if !exhaustive {
                group.outgoing.push(group.incoming);
            }
            *self.locals() = merged(group.outgoing);
        }
        for (id, branch) in branches {
            match groups.iter_mut().find(|group| group.id == id) {
                Some(group) if group.branch != branch => {
                    group.branch = branch;
                    group.visited += 1;
                    let locals = std::mem::replace(self.locals(), group.incoming.clone());
                    group.outgoing.push(locals);
                }
                Some(_) => {}
                None => {
                    let incoming = self.locals().clone();
                    groups.push(Group {
                        id,
                        branch,
                        visited: 1,
                        incoming,
                        outgoing: Vec::new(),
                    });
                }
            }
        }
    }
}
