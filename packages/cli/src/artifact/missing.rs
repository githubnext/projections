//! Notices for the declared inputs an extraction lacks at its revision (its `missingInputs`): paths that don't
//! exist there, and patterns (`src/*.ts`) that match no files.

use serde_json::Value;

/// At most this many missing inputs are named in a notice.
const MAX_NAMED_INPUTS: usize = 5;

/// The declared inputs an extraction document records as missing at its revision.
pub fn missing_inputs(document: &Value) -> Vec<String> {
    document["extraction"]["missingInputs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// How notices name an extraction's revision: `the working tree`, or the
/// commit's first eight hex digits as code.
pub fn revision_name(document: &Value) -> String {
    let revision = &document["provenance"]["revision"];
    if revision["kind"] == "working-tree" {
        return "the working tree".into();
    }
    let commit = revision["commit"].as_str().unwrap_or_default();
    crate::runtime::code(&commit[..commit.len().min(8)])
}

/// Whether what an extraction document describes (a workflow, a manifest, a
/// schema file) is absent at its revision, as the engine reads it
/// ([`projections_engine::presence`]): a reported `presence` wins, and only an
/// extraction that omits it is inferred absent, when it names missing inputs
/// and has no items. `packages/schemas/fixtures/missing-input-notices.json`
/// holds these notices to the Inspector's.
pub fn subject_absent(document: &Value) -> bool {
    projections_engine::presence::read_side(&document["extraction"], "/extraction")
        .is_ok_and(|side| side.presence == projections_engine::SidePresence::Absent)
}

/// Missing inputs of one kind, as a notice names them: paths, which don't exist, or patterns (`src/*.ts`), which match
/// no files.
struct Missing {
    /// The inputs as code spans in a sentence: `` `a` ``, `` `a` and `b` ``, `` `a`, `b` and `c` ``, and how many more
    /// past [`MAX_NAMED_INPUTS`].
    named: String,
    one: bool,
    pattern: bool,
}

impl Missing {
    /// How they are missing, agreeing with them: `doesn't exist`, `match no files`.
    fn lacking(&self) -> &'static str {
        match (self.pattern, self.one) {
            (false, true) => "doesn't exist",
            (false, false) => "don't exist",
            (true, true) => "matches no files",
            (true, false) => "match no files",
        }
    }

    /// What is missing, with the verb agreeing: `` `a` doesn't exist ``, `` `src/*.ts` matches no files ``.
    fn clause(&self) -> String {
        format!("{} {}", self.named, self.lacking())
    }

    /// What a comparison shows of it at the revision that has it.
    fn contents(&self) -> &'static str {
        match (self.pattern, self.one) {
            (false, true) => "its contents",
            (false, false) => "their contents",
            (true, true) => "the contents of the files it matches",
            (true, false) => "the contents of the files they match",
        }
    }

    fn it(&self) -> &'static str {
        if self.one { "it" } else { "them" }
    }

    /// When a comparison adds or removes what the projection describes (`shown`), and these inputs are what one side
    /// lacks: `` `a` is new at `to`: it doesn't exist at `from`, … `` for paths, and for patterns
    /// `` `src/*.ts` matches files at `to` but none at `from`, … ``.
    fn changed(&self, shown: &str, from: &str, to: &str) -> String {
        let (named, one) = (&self.named, self.one);
        if self.pattern {
            let (has, lacks) = if shown == "added" { (to, from) } else { (from, to) };
            let matches = if one { "matches" } else { "match" };
            return format!("{named} {matches} files at {has} but none at {lacks}, so everything in those files shows as {shown}.");
        }
        let (be, subject, exists) = if one { ("is", "it", "exists") } else { ("are", "they", "exist") };
        let (state, verb) = if shown == "added" {
            ("new", self.lacking())
        } else {
            ("removed", exists)
        };
        format!(
            "{named} {be} {state} at {to}: {subject} {verb} at {from}, so everything in {} shows as {shown}.",
            self.it()
        )
    }
}

/// Whether a declared input is a pattern (`src/*.ts`), which matches files rather than naming one.
fn pattern(input: &str) -> bool {
    input.contains(['*', '?', '['])
}

/// `inputs` as notices name them: the paths, then the patterns.
fn missing(inputs: &[String]) -> Vec<Missing> {
    let (patterns, paths): (Vec<&String>, Vec<&String>) = inputs.iter().partition(|input| pattern(input));
    [(paths, false), (patterns, true)]
        .into_iter()
        .filter(|(inputs, _)| !inputs.is_empty())
        .map(|(inputs, pattern)| {
            let mut named: Vec<String> = inputs
                .iter()
                .take(MAX_NAMED_INPUTS)
                .map(|input| crate::runtime::code(input))
                .collect();
            if inputs.len() > MAX_NAMED_INPUTS {
                named.push(format!("{} more", inputs.len() - MAX_NAMED_INPUTS));
            }
            let named = match named.split_last() {
                Some((last, [])) => last.clone(),
                Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
                None => String::new(),
            };
            Missing {
                named,
                one: inputs.len() == 1,
                pattern,
            }
        })
        .collect()
}

/// Notices for the declared inputs either side of a comparison lacks: missing
/// before, their contents show as added; missing after, as removed. A pattern
/// lacks them when it matches no files. When what the projection describes is
/// absent on one side only ([`projections_engine::presence_change`]), the
/// change adds or removes it, and the notice says so.
pub fn missing_input_notices(before: &Value, after: &Value) -> Vec<String> {
    use projections_engine::Transition;
    let (missing_before, missing_after) = (missing_inputs(before), missing_inputs(after));
    let both: Vec<String> = missing_before.iter().filter(|path| missing_after.contains(path)).cloned().collect();
    let only = |paths: &[String]| -> Vec<String> { paths.iter().filter(|path| !both.contains(path)).cloned().collect() };
    let change = projections_engine::presence_change(&before["extraction"], &after["extraction"])
        .ok()
        .map(|pair| pair.change);
    let (from, to) = (revision_name(before), revision_name(after));
    let mut notices = vec![];
    for (paths, side, shown, transition) in [
        (only(&missing_before), before, "added", Transition::Added),
        (only(&missing_after), after, "removed", Transition::Removed),
    ] {
        for group in missing(&paths) {
            notices.push(if change == Some(transition) {
                group.changed(shown, &from, &to)
            } else {
                format!(
                    "{} at {}, so {} show as {shown}.",
                    group.clause(),
                    revision_name(side),
                    group.contents()
                )
            });
        }
    }
    for group in missing(&both) {
        notices.push(format!(
            "{} at {from} or {to}, so there is nothing of {} to compare.",
            group.clause(),
            group.it()
        ));
    }
    notices
}

/// The notice for an extraction whose revision lacks declared inputs: when
/// what it describes is absent ([`subject_absent`]), that the projection has
/// nothing to show there.
pub fn missing_input_notice(document: &Value) -> Option<String> {
    let groups = missing(&missing_inputs(document));
    if groups.is_empty() {
        return None;
    }
    let revision = revision_name(document);
    Some(if subject_absent(document) {
        format!(
            "Projection {} has nothing to show at {revision}: {} there.",
            crate::runtime::code(document["projection"]["id"].as_str().unwrap_or_default()),
            clauses(&groups)
        )
    } else {
        groups
            .iter()
            .map(|group| format!("{} at {revision}, so {} aren't shown.", group.clause(), group.contents()))
            .collect::<Vec<_>>()
            .join(" ")
    })
}

/// Every kind of missing input in one clause: `` `a` doesn't exist and `src/*.ts` matches no files ``.
fn clauses(groups: &[Missing]) -> String {
    groups.iter().map(Missing::clause).collect::<Vec<_>>().join(" and ")
}

/// The declared inputs an extraction lacks at its revision in one clause, as a notice that what it describes is absent
/// names them: `` `a` doesn't exist and `src/*.ts` matches no files ``.
pub fn missing_input_clauses(document: &Value) -> String {
    clauses(&missing(&missing_inputs(document)))
}

/// The declared inputs an extraction lacks at its revision, as a check names them: `` Declared input `a` doesn't exist
/// at the working tree. `` or `` Declared input `src/*.ts` matches no files at … ``, one sentence for each kind.
pub fn missing_input_sentences(document: &Value) -> String {
    let revision = revision_name(document);
    missing(&missing_inputs(document))
        .iter()
        .map(|group| {
            let noun = match (group.pattern, group.one) {
                (false, true) => "input",
                (false, false) => "inputs",
                (true, true) => "input pattern",
                (true, false) => "input patterns",
            };
            format!("Declared {noun} {} at {revision}.", group.clause())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lacking(commit: &str, missing: &[&str], entities: usize) -> Value {
        json!({
            "projection": {"id": "api"},
            "provenance": {"revision": {"kind": "commit", "commit": commit}},
            "extraction": {"missingInputs": missing, "entities": vec![json!({}); entities]},
        })
    }

    #[test]
    fn a_pattern_that_matches_no_files_says_so_rather_than_that_it_doesnt_exist() {
        let before = lacking("aaaaaaaaaa", &["src/*.ts", "tsconfig.json"], 1);
        let after = lacking("bbbbbbbbbb", &["src/*.ts"], 1);
        assert_eq!(
            missing_input_notices(&before, &after),
            [
                "`tsconfig.json` doesn't exist at `aaaaaaaa`, so its contents show as added.",
                "`src/*.ts` matches no files at `aaaaaaaa` or `bbbbbbbb`, so there is nothing of it to compare.",
            ]
        );
        assert_eq!(
            missing_input_notices(&lacking("aaaaaaaaaa", &["a/*.ts", "b/*.ts"], 1), &lacking("bbbbbbbbbb", &[], 1)),
            ["`a/*.ts` and `b/*.ts` match no files at `aaaaaaaa`, so the contents of the files they match show as added."]
        );
        assert_eq!(
            missing_input_notice(&before).as_deref(),
            Some(
                "`tsconfig.json` doesn't exist at `aaaaaaaa`, so its contents aren't shown. `src/*.ts` matches no files at `aaaaaaaa`, so the contents of the files it matches aren't shown."
            )
        );
        assert_eq!(
            missing_input_notice(&lacking("aaaaaaaaaa", &["src/*.ts", "tsconfig.json"], 0)).as_deref(),
            Some(
                "Projection `api` has nothing to show at `aaaaaaaa`: `tsconfig.json` doesn't exist and `src/*.ts` matches no files there."
            )
        );
        assert_eq!(
            missing_input_sentences(&before),
            "Declared input `tsconfig.json` doesn't exist at `aaaaaaaa`. Declared input pattern `src/*.ts` matches no files at `aaaaaaaa`."
        );
    }
    #[test]
    fn a_pattern_subject_added_or_removed_says_it_matches_files_on_one_side_only() {
        let (absent, present) = (
            lacking("aaaaaaaaaa", &["src/*.ts", "tsconfig.json"], 0),
            lacking("bbbbbbbbbb", &[], 1),
        );
        assert_eq!(
            missing_input_notices(&absent, &present),
            [
                "`tsconfig.json` is new at `bbbbbbbb`: it doesn't exist at `aaaaaaaa`, so everything in it shows as added.",
                "`src/*.ts` matches files at `bbbbbbbb` but none at `aaaaaaaa`, so everything in those files shows as added.",
            ]
        );
        assert_eq!(
            missing_input_notices(&present, &lacking("aaaaaaaaaa", &["a/*.ts", "b/*.ts"], 0)),
            ["`a/*.ts` and `b/*.ts` match files at `bbbbbbbb` but none at `aaaaaaaa`, so everything in those files shows as removed."]
        );
    }
}
