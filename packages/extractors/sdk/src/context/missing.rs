//! The declared inputs the examined revision lacks, recorded during a run, and the
//! `missingInputs` they add to its extraction.

use super::Context;
use anyhow::Result;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

impl Context {
    /// Whether the declared input `relative` (a file or folder an input names)
    /// exists at the examined revision. One that doesn't is recorded as missing:
    /// the revision predates it, or it was removed, so the extraction describes the
    /// revision without it and says so ([`Context::finish`]) rather than failing.
    /// One that holds a `\`, as no declared path may, is an error
    /// ([`crate::declared`]).
    pub fn input_exists(&self, relative: &str) -> Result<bool> {
        crate::declared(relative)?;
        let exists = self.exists(relative)?;
        if !exists {
            self.missing_input(relative);
        }
        Ok(exists)
    }

    /// Records a declared input the examined revision lacks: a path that doesn't
    /// exist, or a glob that matches no file.
    pub fn missing_input(&self, input: &str) {
        let input = input.trim_start_matches("./").trim_end_matches('/');
        self.missing.lock().expect("missing inputs lock").insert(input.to_owned());
    }

    /// The declared inputs recorded as missing, in byte order, with the
    /// subject's anchors when none of them exists
    /// ([`Context::subject_exists`]): the `missingInputs` that
    /// [`Context::finish`] adds.
    pub fn missing_inputs(&self) -> Vec<String> {
        self.missing_with_anchors(false)
    }

    /// [`Context::missing_inputs`], with the subject's anchors also when the
    /// extractor reports it absent itself (`reported_absent`).
    pub(super) fn missing_with_anchors(&self, reported_absent: bool) -> Vec<String> {
        let mut missing = self.missing.lock().expect("missing inputs lock").clone();
        missing.extend(self.lacking_anchors(reported_absent));
        missing.into_iter().collect()
    }
}

/// Adds `missing` to `extraction`'s `missingInputs`: their union with those it
/// gives, in byte order. Leaves a `missingInputs` that isn't an array of strings
/// as the extractor gave it, so the runner reports it, rather than replacing it
/// with a valid one.
pub(super) fn add(extraction: &mut Map<String, Value>, missing: Vec<String>) {
    let mut union: BTreeSet<String> = missing.into_iter().collect();
    match extraction.get("missingInputs") {
        None => {}
        Some(Value::Array(given)) if given.iter().all(Value::is_string) => {
            union.extend(given.iter().filter_map(Value::as_str).map(str::to_owned));
        }
        Some(_) => return,
    }
    extraction.insert("missingInputs".to_owned(), Value::from(union.into_iter().collect::<Vec<_>>()));
}
