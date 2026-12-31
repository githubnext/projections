//! `no-cycles`: strongly connected components of the selected relationships.

use super::words::{CYCLE, SELF_RELATION};
use super::{Evaluation, Subject, Violation};
use crate::structural::model::*;
use projections_engine::messages::Message;
use projections_engine::utf16_cmp;
use serde_json::json;

impl Subject<'_> {
    pub(super) fn no_cycles(&self, rule: &Rule, select: &Selection, evaluation: &mut Evaluation) -> Result<(), String> {
        let (selected, from, to) = self.selection(select)?;
        evaluation.ends_matched = Self::ends_matched(&from, &to);
        evaluation.selected = selected.iter().filter(|&&yes| yes).count();
        for (members, indexes) in self.components(&selected) {
            let ids: Vec<String> = members.iter().map(|&member| self.entity_id(member).to_owned()).collect();
            let keys = json!({"members": ids});
            let names: Vec<&str> = members.iter().map(|&member| self.entity_name(member)).collect();
            let message = match names.as_slice() {
                [entity] => Message::new(SELF_RELATION).arg("entity", *entity),
                _ => Message::new(CYCLE).arg("members", names),
            };
            let (message, words) = self.custom_message(rule, &keys, &[], message.arg("rule", rule.id.as_str()))?;
            evaluation.violations.push(Violation {
                keys,
                message,
                words,
                entities: ids,
                relationships: indexes.iter().map(|&index| self.relationship_id(index)).collect(),
                indexes,
            });
        }
        Ok(())
    }

    /// Strongly connected components of more than one entity, and entities
    /// related to themselves, each with the selected relationships inside it,
    /// sorted by their first member.
    pub(super) fn components(&self, selected: &[bool]) -> Vec<(Vec<usize>, Vec<usize>)> {
        let count = self.entities.len();
        let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); count];
        let mut edges: Vec<(usize, usize, usize)> = Vec::new();
        for (index, relationship) in self.relationships.iter().enumerate() {
            if selected[index]
                && let Some((source, target)) = self.ends(relationship)
            {
                adjacency[source].push(target);
                edges.push((source, target, index));
            }
        }
        // Tarjan's algorithm, iteratively.
        let mut order = vec![usize::MAX; count];
        let mut low = vec![0; count];
        let mut on_stack = vec![false; count];
        let mut stack = Vec::new();
        let mut next = 0;
        let mut component_of = vec![usize::MAX; count];
        let mut components: Vec<Vec<usize>> = Vec::new();
        for start in 0..count {
            if order[start] != usize::MAX {
                continue;
            }
            let mut work: Vec<(usize, usize)> = vec![(start, 0)];
            order[start] = next;
            low[start] = next;
            next += 1;
            stack.push(start);
            on_stack[start] = true;
            while let Some(&mut (node, ref mut position)) = work.last_mut() {
                if *position < adjacency[node].len() {
                    let child = adjacency[node][*position];
                    *position += 1;
                    if order[child] == usize::MAX {
                        order[child] = next;
                        low[child] = next;
                        next += 1;
                        stack.push(child);
                        on_stack[child] = true;
                        work.push((child, 0));
                    } else if on_stack[child] {
                        low[node] = low[node].min(order[child]);
                    }
                    continue;
                }
                work.pop();
                if let Some(&(parent, _)) = work.last() {
                    low[parent] = low[parent].min(low[node]);
                }
                if low[node] == order[node] {
                    let mut members = Vec::new();
                    loop {
                        let member = stack.pop().expect("the component is on the stack");
                        on_stack[member] = false;
                        component_of[member] = components.len();
                        members.push(member);
                        if member == node {
                            break;
                        }
                    }
                    components.push(members);
                }
            }
        }
        // Each selected relationship inside a component, grouped in one pass.
        let mut inside: Vec<Vec<usize>> = vec![Vec::new(); components.len()];
        for (source, target, index) in &edges {
            if component_of[*source] == component_of[*target] {
                inside[component_of[*source]].push(*index);
            }
        }
        let mut found = Vec::new();
        for (members, inside) in components.into_iter().zip(inside) {
            if members.len() > 1 || !inside.is_empty() {
                let mut members = members;
                members.sort_by(|a, b| utf16_cmp(self.entity_id(*a), self.entity_id(*b)));
                found.push((members, inside));
            }
        }
        found.sort_by(|(a, _), (b, _)| utf16_cmp(self.entity_id(a[0]), self.entity_id(b[0])));
        found
    }
}
