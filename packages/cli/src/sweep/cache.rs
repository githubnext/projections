//! A sweep's extractions, by definition digest and Git tree, and how long it keeps each one. A full extraction can be large (a Go module's
//! public API, tens of thousands of items, is hundreds of megabytes in memory), and a sweep reads each one only to
//! compare it in the cells of the changes on either side of its revision. A command that sweeps once (`explore
//! --sweep`, `adopt`) keeps only those cells, the small summaries it ranks and bookmarks from, so it drops each
//! extraction as soon as the sweep has reported every cell comparing it ([`Retention::Sweep`]): its memory then
//! stays at a change or two's extractions per worker, however many changes it sweeps. A long-running service that
//! sweeps the same changes again as a definition is tuned keeps them for its later sweeps ([`Retention::Shared`]).

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
};

use serde_json::Value;

/// Cached extractions kept at most; the oldest are dropped first.
const MAX_CACHED: usize = 2000;

/// Extractions by definition digest and Git tree, kept for one sweep or shared by sweeps ([`Retention`]).
#[derive(Default)]
pub struct Cache {
    entries: Mutex<Entries>,
    retention: Retention,
}

#[derive(Default)]
struct Entries {
    values: HashMap<String, Arc<Value>>,
    /// Keys, oldest first.
    order: VecDeque<String>,
}

impl Cache {
    /// A cache for a command that sweeps once: each extraction is dropped as soon as the sweep has reported every
    /// cell comparing it ([`Retention::Sweep`]).
    pub fn for_one_sweep() -> Self {
        Self {
            retention: Retention::Sweep,
            ..Self::default()
        }
    }

    pub(super) fn get(&self, key: &str) -> Option<Arc<Value>> {
        self.entries
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .values
            .get(key)
            .cloned()
    }

    pub(super) fn insert(&self, key: String, value: Arc<Value>) {
        self.insert_bounded(key, value, MAX_CACHED);
    }

    pub(super) fn insert_bounded(&self, key: String, value: Arc<Value>, limit: usize) {
        let mut entries = self.entries.lock().unwrap_or_else(|error| error.into_inner());
        if entries.values.insert(key.clone(), value).is_none() {
            entries.order.push_back(key);
        }
        while entries.order.len() > limit {
            if let Some(oldest) = entries.order.pop_front() {
                entries.values.remove(&oldest);
            }
        }
    }

    /// Drops `key`'s extraction, which the running sweep no longer reads, when this cache keeps extractions only for
    /// it ([`Retention::Sweep`]).
    pub(super) fn release(&self, key: &str) {
        if self.retention != Retention::Sweep {
            return;
        }
        let mut entries = self.entries.lock().unwrap_or_else(|error| error.into_inner());
        if entries.values.remove(key).is_some() {
            entries.order.retain(|kept| kept != key);
        }
    }

    /// How many extractions it holds.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.entries.lock().unwrap_or_else(|error| error.into_inner()).values.len()
    }
}

/// How long a [`Cache`] keeps an extraction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Retention {
    /// For later sweeps too, up to [`MAX_CACHED`] extractions, the oldest dropped first.
    #[default]
    Shared,
    /// Only while the sweep running still has a cell to compare it in ([`Uses`]).
    Sweep,
}

/// How many of a running sweep's cells still to be reported compare each extraction, by its cache key: one use for
/// each side of each cell, so a revision two changes share (one's `before`, the next's `after`), or two revisions with
/// the same tree, is dropped only when the last cell comparing it has been reported.
pub(super) struct Uses {
    remaining: Mutex<HashMap<String, usize>>,
}

impl Uses {
    /// The uses of `keys`, one for each time a key is named.
    pub(super) fn new(keys: impl IntoIterator<Item = String>) -> Self {
        let mut remaining = HashMap::new();
        for key in keys {
            *remaining.entry(key).or_insert(0) += 1;
        }
        Self {
            remaining: Mutex::new(remaining),
        }
    }

    /// Counts one use of `key` done: whether it was the last, so nothing in the sweep reads its extraction again.
    pub(super) fn done(&self, key: &str) -> bool {
        let mut remaining = self.remaining.lock().unwrap_or_else(|error| error.into_inner());
        let Some(count) = remaining.get_mut(key) else {
            return false;
        };
        *count = count.saturating_sub(1);
        if *count > 0 {
            return false;
        }
        remaining.remove(key);
        true
    }
}
