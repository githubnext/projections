//! Enforcement: matching a rule's violations with its exceptions, and what
//! each rule's outcome means in CI once its level and exceptions apply.

mod document;
mod keys;

pub use document::enforce;
use document::takes_exceptions;
use keys::{matches, renamed, subject_of};

use super::evaluate::{Evaluation, Outcome, Subject, Violation};
use super::model::{Level, Recorded, Rule};
use serde_json::{Value, json};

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

enum State {
    Unexcepted,
    Excepted(usize),
    Rejected(usize, String),
}

/// One rule's result in the verification document.
pub fn result(subject: &Subject, rule: &Rule, evaluation: Evaluation, options: &Options, current: bool) -> Value {
    let mut states: Vec<State> = evaluation.violations.iter().map(|_| State::Unexcepted).collect();
    let mut matched: Vec<Vec<usize>> = vec![Vec::new(); rule.exceptions.len()];
    for (index, violation) in evaluation.violations.iter().enumerate() {
        if let Some(position) = rule.exceptions.iter().position(|exception| matches(exception, &violation.keys)) {
            matched[position].push(index);
        }
    }
    let mut error = evaluation.error.clone();
    for (position, exception) in rule.exceptions.iter().enumerate() {
        let indexes = &matched[position];
        if let Some(max) = exception.max
            && indexes.len() > max
        {
            for &index in indexes {
                states[index] = State::Rejected(
                    position,
                    format!(
                        "{} violations on {}, more than the budget of {max}",
                        indexes.len(),
                        subject_of(&exception.keys)
                    ),
                );
            }
            continue;
        }
        for &index in indexes {
            let accepted = match &exception.via {
                None => Ok(true),
                Some(via) => subject.within(via, &evaluation.violations[index]),
            };
            states[index] = match accepted {
                Ok(true) => State::Excepted(position),
                Ok(false) => State::Rejected(position, "a relationship of the violation is outside the entry's `via`".into()),
                Err(message) => {
                    error.get_or_insert(message);
                    State::Unexcepted
                }
            };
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
    let mut moved = Vec::new();
    if conclusive {
        for (position, exception) in rule.exceptions.iter().enumerate() {
            let count = matched[position].len();
            if count == 0 {
                stale.push(json!(exception.pointer));
                // An entry whose IDs the extraction declares renamed names a violation still there: it moves, with its reason.
                if let Some((keys, renames)) = renamed(&exception.keys, &subject.renames) {
                    let probe = super::model::Exception {
                        keys,
                        via: None,
                        max: exception.max,
                        reason: String::new(),
                        pointer: String::new(),
                    };
                    if evaluation
                        .violations
                        .iter()
                        .zip(&states)
                        .any(|(violation, state)| matches!(state, State::Unexcepted) && matches(&probe, &violation.keys))
                    {
                        moved.push(json!({"exception": exception.pointer, "renames": renames}));
                    }
                }
            } else if exception.max.is_some_and(|max| count < max) {
                loose.push(json!(exception.pointer));
            }
        }
    }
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
