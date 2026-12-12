//! Recording (`projections enforce --record`): rewriting a rules file from a
//! canonical, fully covered evaluation, as text, so its comments and order
//! stay. It removes stale exceptions, moves entries whose IDs the extraction
//! declares renamed (keeping their reasons), lowers loose budgets to the
//! violations they cover, records the extractor and identity version the
//! exceptions now hold for, and with `add`, appends an exact entry with an
//! empty reason for each violation no entry matches.
//!
//! Every decision is the evaluator's own judgement of the file
//! ([`super::except::judge`]), so what recording writes is what enforcing
//! the same extraction then accepts.

mod text;

use super::evaluate::{Completeness, Outcome, Subject};
use super::except::{Options, State, judge, takes_exceptions};
use super::model::{Keys, Recorded};
use super::read;
use crate::yaml;
use projections_engine::{Extraction, Failure, fail};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use text::Writer;

/// A violation an entry matches but doesn't accept, once recorded: a person decides it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Undecided {
    pub rule: String,
    pub message: String,
    /// The entry's pointer.
    pub exception: String,
    /// Why the entry doesn't accept it.
    pub why: String,
}

/// What recording changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recording {
    /// The rules file, rewritten.
    pub text: String,
    pub removed: usize,
    pub moved: usize,
    pub lowered: usize,
    pub added: usize,
    pub undecided: Vec<Undecided>,
}

impl Recording {
    pub fn to_json(&self) -> Value {
        json!({
            "text": self.text,
            "removed": self.removed,
            "moved": self.moved,
            "lowered": self.lowered,
            "added": self.added,
            "undecided": self.undecided.iter().map(|undecided| json!({
                "rule": undecided.rule,
                "message": undecided.message,
                "exception": undecided.exception,
                "why": undecided.why,
            })).collect::<Vec<_>>(),
        })
    }
}

/// Whether recording writes `recorded-with`, which says what the IDs the
/// exceptions name mean. It keeps a file's existing `recorded-with` current, and
/// adds one when recording writes IDs: an added entry, or one moved to its
/// renamed IDs. Paying debt down (removing entries, lowering budgets) writes no
/// ID, so it doesn't add one, and a paydown's diff is only the debt paid.
fn writes_recorded_with(file_records: bool, recording: &Recording) -> bool {
    file_records || recording.added > 0 || recording.moved > 0
}

/// How the rules file failed to record: it doesn't load (`true`, its
/// diagnostics), or anything else.
pub type Refusal = (bool, Failure);

/// Records the rules file `text` against an extraction made with the
/// definition's canonical inputs. `extractor` is the extractor and identity
/// version that made it, written as `recorded-with` when
/// [`writes_recorded_with`] says so; the exceptions are judged as current
/// whatever the file records.
pub fn record(
    text: &str,
    extraction: &Value,
    completeness: Completeness,
    extractor: Option<&Recorded>,
    add: bool,
) -> Result<Recording, Refusal> {
    let document = yaml::parse(text).map_err(|failure| (true, failure))?;
    let file = read::read(&document).map_err(|failure| (true, failure))?;
    Extraction::from_json(extraction, "/extraction").map_err(|failure| (false, failure))?;
    let subject = Subject::new(&file, extraction, completeness);
    let options = Options {
        canonical_inputs: true,
        ..Options::default()
    };
    let refuse = |pointer: &str, message: String| (false, fail("record", pointer, &message));
    let mut writer = Writer::new(text, &document);
    let mut recording = Recording::default();
    let mut judged = Vec::new();
    for rule in &file.rules {
        let evaluation = subject.evaluate(rule);
        let judgement = judge(&subject, rule, &evaluation, &options, true);
        if !evaluation.gaps.is_empty() || judgement.outcome == Outcome::Error {
            let why = judgement.error.as_deref().unwrap_or("its coverage is partial");
            return Err(refuse(&rule.pointer, format!("Rule {} can't be recorded: {why}", rule.id)));
        }
        judged.push((rule, evaluation, judgement));
    }
    for (rule, evaluation, judgement) in &judged {
        let edit = |result: Result<(), String>| result.map_err(|message| refuse(&rule.pointer, message));
        let entries = rule.exceptions.len();
        let mut covered = vec![None; evaluation.violations.len()];
        for moved in &judgement.moved {
            let exception = &rule.exceptions[moved.position];
            let pointer = &exception.pointer;
            recording.moved += 1;
            let ids: Vec<(String, &String)> = match &moved.keys {
                Keys::Ends { from, to } => [("from".to_owned(), from)]
                    .into_iter()
                    .chain(to.iter().map(|to| ("to".to_owned(), to)))
                    .collect(),
                Keys::Entity { entity, .. } => vec![("entity".to_owned(), entity)],
                Keys::Members(members) => members
                    .iter()
                    .enumerate()
                    .map(|(index, member)| (format!("members/{index}"), member))
                    .collect(),
                Keys::Values(_) => Vec::new(),
            };
            for (key, id) in ids {
                edit(writer.set(&format!("{pointer}/{key}"), &json!(id)))?;
            }
            if let Some(max) = exception.max
                && moved.states.len() < max
            {
                edit(writer.set(&format!("{pointer}/max"), &json!(moved.states.len())))?;
                recording.lowered += 1;
            }
            for (index, state) in &moved.states {
                covered[*index] = Some(state);
            }
        }
        let moved: BTreeSet<usize> = judgement.moved.iter().map(|moved| moved.position).collect();
        let removed: Vec<usize> = judgement
            .stale
            .iter()
            .copied()
            .filter(|position| !moved.contains(position))
            .collect();
        recording.removed += removed.len();
        let removing_all = entries > 0 && removed.len() == entries;
        if removing_all {
            edit(writer.delete_exceptions(&rule.pointer, entries))?;
        } else {
            for &position in &removed {
                edit(writer.delete_item(&rule.exceptions[position].pointer))?;
            }
        }
        for &position in &judgement.loose {
            let count = judgement.matched[position].len();
            edit(writer.set(&format!("{}/max", rule.exceptions[position].pointer), &json!(count)))?;
            recording.lowered += 1;
        }
        let mut fresh = Vec::new();
        for (index, violation) in evaluation.violations.iter().enumerate() {
            match covered[index].unwrap_or(&judgement.states[index]) {
                State::Rejected(position, why) => recording.undecided.push(Undecided {
                    rule: rule.id.clone(),
                    message: violation.message.clone(),
                    exception: rule.exceptions[*position].pointer.clone(),
                    why: why.clone(),
                }),
                State::Unexcepted => fresh.push(&violation.keys),
                State::Excepted(_) => {}
            }
        }
        if add && takes_exceptions(rule) && !fresh.is_empty() {
            recording.added += fresh.len();
            let kept = (entries > 0 && !removing_all).then_some(entries);
            edit(writer.append(&rule.pointer, kept, &fresh))?;
        }
    }
    if let Some(Recorded { extractor, version }) = extractor
        && writes_recorded_with(file.recorded_with.is_some(), &recording)
    {
        writer
            .recorded_with(extractor, version)
            .map_err(|message| refuse("/recorded-with", message))?;
    }
    recording.text = writer.finish();
    // What recording wrote reads back.
    yaml::parse(&recording.text).map_err(|failure| refuse("", format!("The recorded rules file doesn't parse: {failure:?}")))?;
    Ok(recording)
}

#[cfg(test)]
mod tests;
