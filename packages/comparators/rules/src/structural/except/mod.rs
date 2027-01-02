//! Enforcement: matching a rule's violations with its exceptions, and what
//! each rule's outcome means in CI once its level and exceptions apply.

mod document;
pub(super) mod keys;

pub use document::enforce;
pub(super) use document::takes_exceptions;
use keys::{clashes, matches, renamed, subject_of};

use super::evaluate::{Evaluation, Outcome, Subject, Violation};
use super::model::{Keys, Level, Recorded, Ref, RelationshipSelector, Rule};
use serde_json::{Map, Value, json};

/// How a verification is run.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The extraction was made with the inputs the projection definition
    /// declares, so a missing violation can make an exception stale.
    pub canonical_inputs: bool,
    /// An inconclusive rule fails, rather than warns.
    pub strict: bool,
    /// The extractor and identity version that made the extraction. When the
    /// rules file records others, its exceptions' IDs may mean other items, so
    /// no exception is found stale or loose.
    pub extractor: Option<Recorded>,
}

/// What became of one violation.
pub(in crate::structural) enum State {
    Unexcepted,
    /// The entry at this position accepted it.
    Excepted(usize),
    /// The entry at this position matched it but didn't accept it, and why.
    Rejected(usize, String),
}

/// A stale entry whose IDs the extraction declares renamed, and which, renamed,
/// names violations no entry matches: recording moves it, with its reason.
pub(in crate::structural) struct Moved {
    pub position: usize,
    /// The entry's keys once moved.
    pub keys: Keys,
    /// Each renamed ID to its current one.
    pub renames: Map<String, Value>,
    /// The violations the entry will match once moved, and how it will judge each.
    pub states: Vec<(usize, State)>,
}

/// One rule's exceptions judged against its violations: what the verification
/// document reports, and what recording rewrites.
pub(in crate::structural) struct Judgement {
    pub outcome: Outcome,
    pub error: Option<String>,
    /// Each violation's state, by index.
    pub states: Vec<State>,
    /// The violations each entry matches, by position.
    pub matched: Vec<Vec<usize>>,
    /// Entries matching no violation, by position: only from a conclusive evaluation.
    pub stale: Vec<usize>,
    /// Budgets above the violations they match.
    pub loose: Vec<usize>,
    pub moved: Vec<Moved>,
}

/// How an entry, its keys, budget and `via` (at `position`), judges the
/// violations it matches: over its budget it accepts none of them, and it
/// accepts no violation with a relationship outside its `via`. `Err` when
/// `via` can't be evaluated.
fn accept(
    subject: &Subject,
    entry: (&Keys, Option<usize>, Option<&Ref<RelationshipSelector>>),
    position: usize,
    indexes: &[usize],
    violations: &[Violation],
) -> Vec<(usize, Result<State, String>)> {
    let (keys, max, via) = entry;
    if let Some(max) = max
        && indexes.len() > max
    {
        let why = format!(
            "{} violations on {}, more than the budget of {max}",
            indexes.len(),
            subject_of(keys)
        );
        return indexes
            .iter()
            .map(|&index| (index, Ok(State::Rejected(position, why.clone()))))
            .collect();
    }
    indexes
        .iter()
        .map(|&index| {
            let accepted = match via {
                None => Ok(true),
                Some(via) => subject.within(via, &violations[index]),
            };
            let state = accepted.map(|accepted| {
                if accepted {
                    State::Excepted(position)
                } else {
                    State::Rejected(position, "a relationship of the violation is outside the entry's `via`".into())
                }
            });
            (index, state)
        })
        .collect()
}

/// Judges a rule's exceptions against its evaluation.
pub(in crate::structural) fn judge(subject: &Subject, rule: &Rule, evaluation: &Evaluation, options: &Options, current: bool) -> Judgement {
    let violations = &evaluation.violations;
    let mut states: Vec<State> = violations.iter().map(|_| State::Unexcepted).collect();
    let mut matched: Vec<Vec<usize>> = vec![Vec::new(); rule.exceptions.len()];
    for (index, violation) in violations.iter().enumerate() {
        if let Some(position) = rule
            .exceptions
            .iter()
            .position(|exception| matches(&exception.keys, exception.max, &violation.keys))
        {
            matched[position].push(index);
        }
    }
    let mut error = evaluation.error.clone();
    for (position, exception) in rule.exceptions.iter().enumerate() {
        let entry = (&exception.keys, exception.max, exception.via.as_ref());
        for (index, state) in accept(subject, entry, position, &matched[position], violations) {
            states[index] = state.unwrap_or_else(|message| {
                error.get_or_insert(message);
                State::Unexcepted
            });
        }
    }
    let mut outcome = evaluation.outcome;
    if error.is_some() {
        outcome = Outcome::Error;
    }
    // Stale and loose are conclusions from an absence: drawn only from a canonical, fully covered evaluation.
    let conclusive = options.canonical_inputs && current && evaluation.gaps.is_empty() && outcome != Outcome::Error;
    let mut stale = Vec::new();
    let mut loose = Vec::new();
    if conclusive {
        for (position, exception) in rule.exceptions.iter().enumerate() {
            let count = matched[position].len();
            if count == 0 {
                stale.push(position);
            } else if exception.max.is_some_and(|max| count < max) {
                loose.push(position);
            }
        }
    }
    // An entry whose IDs the extraction declares renamed names a violation still there: it moves, with its reason,
    // unless, moved, it would stand beside an entry it clashes with.
    let mut moved: Vec<Moved> = Vec::new();
    let movable = states.iter().any(|state| matches!(state, State::Unexcepted));
    for &position in stale.iter().filter(|_| movable) {
        let exception = &rule.exceptions[position];
        let Some((keys, renames)) = renamed(&exception.keys, &subject.renames) else {
            continue;
        };
        let staying = rule
            .exceptions
            .iter()
            .enumerate()
            .filter(|(other, _)| !matched[*other].is_empty())
            .map(|(_, other)| (&other.keys, other.max))
            .chain(moved.iter().map(|other| (&other.keys, rule.exceptions[other.position].max)));
        if staying.into_iter().any(|other| clashes((&keys, exception.max), other)) {
            continue;
        }
        let indexes: Vec<usize> = violations
            .iter()
            .zip(&states)
            .enumerate()
            .filter(|(_, (violation, state))| matches!(state, State::Unexcepted) && matches(&keys, exception.max, &violation.keys))
            .map(|(index, _)| index)
            .collect();
        if indexes.is_empty() {
            continue;
        }
        let entry = (&keys, exception.max, exception.via.as_ref());
        // A `via` that can't be evaluated leaves the entry stale, rather than moving it to fail.
        let Ok(judged) = accept(subject, entry, position, &indexes, violations)
            .into_iter()
            .map(|(index, state)| state.map(|state| (index, state)))
            .collect::<Result<Vec<_>, String>>()
        else {
            continue;
        };
        moved.push(Moved {
            position,
            keys,
            renames,
            states: judged,
        });
    }
    Judgement {
        outcome,
        error,
        states,
        matched,
        stale,
        loose,
        moved,
    }
}

/// One rule's result in the verification document.
pub fn result(subject: &Subject, rule: &Rule, evaluation: Evaluation, options: &Options, current: bool) -> Value {
    let Judgement {
        outcome,
        error,
        states,
        stale,
        loose,
        moved,
        ..
    } = judge(subject, rule, &evaluation, options, current);
    let pointers = |positions: Vec<usize>| -> Vec<Value> {
        positions
            .into_iter()
            .map(|position| json!(rule.exceptions[position].pointer))
            .collect()
    };
    let moved: Vec<Value> = moved
        .into_iter()
        .map(|moved| json!({"exception": rule.exceptions[moved.position].pointer, "renames": moved.renames}))
        .collect();
    let (stale, loose) = (pointers(stale), pointers(loose));
    let violations: Vec<Value> = if outcome == Outcome::Error {
        Vec::new()
    } else {
        evaluation
            .violations
            .iter()
            .zip(&states)
            .map(|(violation, state)| violation_json(violation, state, rule))
            .collect()
    };
    let excepted = states.iter().filter(|state| matches!(state, State::Excepted(_))).count();
    let unexcepted = violations.len() - excepted.min(violations.len());
    let enforcement = if outcome == Outcome::Error || !stale.is_empty() || !loose.is_empty() {
        "fail"
    } else if unexcepted > 0 {
        match rule.level {
            Level::Required => "fail",
            Level::Advisory => "warn",
        }
    } else if outcome == Outcome::Inconclusive {
        if options.strict { "fail" } else { "warn" }
    } else {
        "pass"
    };
    let mut result = json!({
        "rule": rule.id,
        "description": rule.description,
        "body": rule.body.name(),
        "level": rule.level.name(),
        "outcome": outcome.name(),
        "coverage": if evaluation.gaps.is_empty() { "complete" } else { "partial" },
        "selected": evaluation.selected,
        "violations": violations,
        "enforcement": enforcement,
        "excepted": if outcome == Outcome::Error { 0 } else { excepted },
        "unexcepted": unexcepted,
        "staleExceptions": stale,
        "pointer": rule.pointer,
        "takesExceptions": takes_exceptions(rule),
        "looseExceptions": loose,
        "movedExceptions": moved,
    });
    if !evaluation.gaps.is_empty() {
        result["missing"] = json!(evaluation.gaps);
    }
    if evaluation.inconclusive > 0 {
        result["inconclusive"] = json!(evaluation.inconclusive);
    }
    if let Some(error) = error {
        result["error"] = json!(error);
    }
    result
}

fn violation_json(violation: &Violation, state: &State, rule: &Rule) -> Value {
    let mut value = violation.keys.clone();
    value["message"] = json!(violation.message);
    if let Some(words) = &violation.words {
        value["words"] = json!([projections_engine::message_json(words)]);
    }
    value["evidence"] = json!({"entities": violation.entities, "relationships": violation.relationships});
    match state {
        State::Unexcepted => {}
        State::Excepted(position) => {
            value["exception"] = json!(rule.exceptions[*position].pointer);
            value["reason"] = json!(rule.exceptions[*position].reason);
        }
        State::Rejected(position, why) => {
            value["rejectedBy"] = json!({"exception": rule.exceptions[*position].pointer, "why": why});
        }
    }
    value
}
