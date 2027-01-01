//! What qualifies a comparison, or a projection a command shows (its notices), in the CLI's own words (decision 0222):
//! each notice the CLI says is a message of its English catalog ([`crate::words`]), with its English formatted from
//! that catalog. A comparison records each twice while the string list is replaced in three steps
//! (docs/maintainers/schema-publishing.md#replacing-a-field): as its English in `notices`, and as `{message, words}` in
//! `noticeEntries`, whose words hosts say in the viewer's language.
//!
//! A notice worded from a comparison's own data (what produced its sides, `attribution`, and the declared inputs a side
//! lacks, `missingInputs`) is English alone ([`Notice::plain`]): its sentences join clauses that vary independently,
//! which one message would have to say as fragments or in hundreds of variants, and hosts word them from that data
//! themselves (`attributionNotices` and the Inspector's missing-input notices).

use crate::limitation::Limitation;
use crate::words::{english, naming};
use projections_engine::message_json;
use projections_engine::messages::Message;
use serde_json::{Value, json};

mod read;
#[cfg(test)]
mod tests;

pub use read::{english_of, entries_of};

/// The submodules and special entries neither side of a comparison materialized.
pub(crate) const ENTRIES_NOT_COMPARED: &str = "cli.entries-not-compared";
/// A comparison whose head changes the projection's comparator file, read from CI's artifacts.
pub(crate) const COMPARATOR_FILE_CHANGED: &str = "cli.comparator-file-changed";
/// A revision that doesn't define the projection, so it was extracted with the working tree's definition.
pub(crate) const UNDEFINED_AT_REVISION: &str = "cli.undefined-at-revision";
/// Two revisions that don't define the projection, so both were extracted with the working tree's definition.
pub(crate) const UNDEFINED_AT_BOTH: &str = "cli.undefined-at-both";
/// A bookmark whose revisions don't define its projection, so both were extracted with the bookmarks file's definition.
pub(crate) const BOOKMARK_UNDEFINED: &str = "cli.bookmark-undefined";
/// Both revisions extracted with one revision's definition (`definition`).
pub(crate) const EXTRACTED_WITH_DEFINITION: &str = "cli.extracted-with-definition";
/// The other revision doesn't define the projection; the comparison uses the `side` revision's definition.
pub(crate) const OTHER_REVISION_UNDEFINED: &str = "cli.other-revision-undefined";
/// The other revision changes the projection's definition; the comparison uses the `side` revision's.
pub(crate) const OTHER_REVISION_CHANGES_DEFINITION: &str = "cli.other-revision-changes-definition";
/// The other revision changes the projection's component code (`sources`); the comparison uses the `side` revision's.
pub(crate) const OTHER_REVISION_CHANGES_CODE: &str = "cli.other-revision-changes-code";
/// A projection the `side` revision doesn't define, shown at the other revision alone.
pub(crate) const SHOWN_AT_ONE_REVISION: &str = "cli.shown-at-one-revision";
/// A package manager that isn't on `PATH` (`unavailable`), so commits couldn't install their own packages.
pub(crate) const PACKAGE_MANAGER_MISSING: &str = "cli.package-manager-missing";
/// Commits whose own Node packages failed to install, how (`failure`), what it said first and its logs.
pub(crate) const OWN_PACKAGES_NOT_INSTALLED: &str = "cli.own-packages-not-installed";
/// A side CI hasn't projected (`reason`), extracted here instead.
pub(crate) const EXTRACTED_HERE: &str = "cli.extracted-here";
/// A comparator file applied in place of the definition's default comparator.
pub(crate) const COMPARATOR_FILE_APPLIED: &str = "cli.comparator-file-applied";
/// A saved comparison another version of a comparator made, checked against its extractions as saved.
pub(crate) const SAVED_COMPARATOR_VERSION: &str = "cli.saved-comparator-version";
/// A built-in definition `projections explore` proposes, used for a projection the repository hasn't adopted.
pub(crate) const CANDIDATE_DEFINITION: &str = "cli.candidate-definition";

/// Every ID a notice has, besides the limitation a notice repeats (`cli.unwritable-paths`).
#[cfg(test)]
pub(crate) const IDS: [&str; 16] = [
    ENTRIES_NOT_COMPARED,
    COMPARATOR_FILE_CHANGED,
    UNDEFINED_AT_REVISION,
    UNDEFINED_AT_BOTH,
    BOOKMARK_UNDEFINED,
    EXTRACTED_WITH_DEFINITION,
    OTHER_REVISION_UNDEFINED,
    OTHER_REVISION_CHANGES_DEFINITION,
    OTHER_REVISION_CHANGES_CODE,
    SHOWN_AT_ONE_REVISION,
    PACKAGE_MANAGER_MISSING,
    OWN_PACKAGES_NOT_INSTALLED,
    EXTRACTED_HERE,
    COMPARATOR_FILE_APPLIED,
    SAVED_COMPARATOR_VERSION,
    CANDIDATE_DEFINITION,
];

/// One notice: its English, and, where a producer said it in its catalog's words, those words (`[{id, args}]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    english: String,
    words: Option<Value>,
}

impl Notice {
    fn said(message: Message) -> Notice {
        Notice {
            english: english(&message),
            words: Some(json!([message_json(&message)])),
        }
    }

    /// A notice in English alone: one worded from a comparison's own data, or one a document saved before entries.
    pub fn plain(english: impl Into<String>) -> Notice {
        Notice {
            english: english.into(),
            words: None,
        }
    }

    /// A notice as a saved entry records it (`{message, words?}`), if it is one.
    pub(crate) fn from_entry(entry: &Value) -> Option<Notice> {
        Some(Notice {
            english: entry["message"].as_str()?.to_owned(),
            words: entry.get("words").cloned(),
        })
    }

    /// Its English, as `notices` records it.
    pub fn english(&self) -> &str {
        &self.english
    }

    /// Its words, if it has them.
    pub fn words(&self) -> Option<&Value> {
        self.words.as_ref()
    }

    /// Its entry, as `noticeEntries` records it: its English and, where it has them, its words.
    pub fn entry(&self) -> Value {
        match &self.words {
            Some(words) => json!({"message": self.english, "words": words}),
            None => json!({"message": self.english}),
        }
    }
}

/// A limitation a comparison repeats as a notice, in the same words.
impl From<&Limitation> for Notice {
    fn from(limitation: &Limitation) -> Notice {
        Notice {
            english: limitation.english().to_owned(),
            words: Some(limitation.entry()["words"].clone()),
        }
    }
}

/// `notices` as a document records them, in order: their English (`notices`) and their entries (`noticeEntries`).
pub fn recorded(notices: &[Notice]) -> (Value, Value) {
    (
        notices.iter().map(Notice::english).collect(),
        notices.iter().map(Notice::entry).collect(),
    )
}

/// Records `notices` on `item` (a comparison, a batch result, a pull request's changed projection) as [`recorded`]
/// says: neither list when there are none.
pub fn set_on(item: &mut Value, notices: &[Notice]) {
    if notices.is_empty() {
        if let Some(object) = item.as_object_mut() {
            object.remove("notices");
            object.remove("noticeEntries");
        }
        return;
    }
    let (english, entries) = recorded(notices);
    item["notices"] = english;
    item["noticeEntries"] = entries;
}

/// The submodules and special `entries` neither side of a comparison materialized, the first `at_most` named.
pub(crate) fn entries_not_compared(entries: &[String], at_most: usize) -> Notice {
    Notice::said(naming(Message::new(ENTRIES_NOT_COMPARED), "entries", entries, at_most))
}

/// The head changes projection `projection`'s comparator file.
pub(crate) fn comparator_file_changed(projection: &str) -> Notice {
    Notice::said(Message::new(COMPARATOR_FILE_CHANGED).arg("projection", projection))
}

/// `revision` doesn't define `projection`, so it was extracted with the working tree's definition.
pub(crate) fn undefined_at_revision(revision: &str, projection: &str) -> Notice {
    Notice::said(
        Message::new(UNDEFINED_AT_REVISION)
            .arg("revision", revision)
            .arg("projection", projection),
    )
}

/// Neither revision defines `projection`, so both were extracted with the working tree's definition.
pub(crate) fn undefined_at_both(projection: &str) -> Notice {
    Notice::said(Message::new(UNDEFINED_AT_BOTH).arg("projection", projection))
}

/// Neither revision of `bookmark` defines `projection`, so both were extracted with the `definition` revision's
/// definition (`working-tree`, or a reference as given), where the bookmarks file is.
pub(crate) fn bookmark_undefined(bookmark: &str, projection: &str, definition: &str) -> Notice {
    Notice::said(
        Message::new(BOOKMARK_UNDEFINED)
            .arg("bookmark", bookmark)
            .arg("projection", projection)
            .arg("definition", definition),
    )
}

/// Both revisions were extracted with the `definition` revision's definition (`working-tree`, or a reference as given)
/// of `projection`.
pub(crate) fn extracted_with_definition(definition: &str, projection: &str) -> Notice {
    Notice::said(
        Message::new(EXTRACTED_WITH_DEFINITION)
            .arg("definition", definition)
            .arg("projection", projection),
    )
}

/// The revision other than `side` (`base` or `head`) doesn't define `projection`.
pub(crate) fn other_revision_undefined(side: &str, projection: &str) -> Notice {
    Notice::said(
        Message::new(OTHER_REVISION_UNDEFINED)
            .arg("side", side)
            .arg("projection", projection),
    )
}

/// The revision other than `side` (`base` or `head`) changes `projection`'s definition.
pub(crate) fn other_revision_changes_definition(side: &str, projection: &str) -> Notice {
    Notice::said(
        Message::new(OTHER_REVISION_CHANGES_DEFINITION)
            .arg("side", side)
            .arg("projection", projection),
    )
}

/// The revision other than `side` (`base` or `head`) changes `projection`'s component code, declared in `sources`.
pub(crate) fn other_revision_changes_code(side: &str, projection: &str, sources: Vec<String>) -> Notice {
    Notice::said(
        Message::new(OTHER_REVISION_CHANGES_CODE)
            .arg("side", side)
            .arg("projection", projection)
            .arg("sources", sources),
    )
}

/// `projection` isn't defined at the `side` revision (`base` or `head`), so it is shown at the other alone.
pub(crate) fn shown_at_one_revision(side: &str, projection: &str) -> Notice {
    Notice::said(Message::new(SHOWN_AT_ONE_REVISION).arg("side", side).arg("projection", projection))
}

/// Without the package manager `unavailable` says is missing, `commits` couldn't install their own Node packages.
pub(crate) fn package_manager_missing(unavailable: &str, commits: Vec<String>) -> Notice {
    Notice::said(
        Message::new(PACKAGE_MANAGER_MISSING)
            .arg("unavailable", unavailable)
            .arg("count", commits.len())
            .arg("commits", commits),
    )
}

/// Installing the own Node packages of `commits` failed as `failure` says, with the lines it `said` first and its `logs`.
pub(crate) fn own_packages_not_installed(commits: Vec<String>, failure: &str, said: Vec<String>, logs: Vec<String>) -> Notice {
    Notice::said(
        Message::new(OWN_PACKAGES_NOT_INSTALLED)
            .arg("count", commits.len())
            .arg("commits", commits)
            .arg("failure", failure)
            .arg("lines", said.len())
            .arg("said", said)
            .arg("logged", logs.len())
            .arg("logs", logs),
    )
}

/// CI hasn't projected `projection` at `commit` for `reason`, so it was extracted here instead.
pub(crate) fn extracted_here(projection: &str, commit: &str, reason: &str) -> Notice {
    Notice::said(
        Message::new(EXTRACTED_HERE)
            .arg("projection", projection)
            .arg("commit", commit)
            .arg("reason", reason),
    )
}

/// Compared with the comparator `file` in place of the definition's default comparator.
pub(crate) fn comparator_file_applied(file: &str) -> Notice {
    Notice::said(Message::new(COMPARATOR_FILE_APPLIED).arg("file", file))
}

/// Another version of `comparator`, with `digest`, made a saved comparison, checked against its extractions as saved.
pub(crate) fn saved_comparator_version(comparator: &str, digest: &str) -> Notice {
    Notice::said(
        Message::new(SAVED_COMPARATOR_VERSION)
            .arg("comparator", comparator)
            .arg("digest", digest),
    )
}

/// `projection` isn't adopted, so this uses the built-in definition `projections explore` proposes.
pub(crate) fn candidate_definition(projection: &str) -> Notice {
    Notice::said(Message::new(CANDIDATE_DEFINITION).arg("projection", projection))
}
