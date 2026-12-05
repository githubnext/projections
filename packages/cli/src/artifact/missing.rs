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
    /// What is missing, with the verb agreeing: `` `a` doesn't exist ``, `` `src/*.ts` matches no files ``.
    fn clause(&self) -> String {
        let verb = match (self.pattern, self.one) {
            (false, true) => "doesn't exist",
            (false, false) => "don't exist",
            (true, true) => "matches no files",
            (true, false) => "match no files",
        };
        format!("{} {verb}", self.named)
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
/// lacks them when it matches no files.
pub fn missing_input_notices(before: &Value, after: &Value) -> Vec<String> {
    let (missing_before, missing_after) = (missing_inputs(before), missing_inputs(after));
    let both: Vec<String> = missing_before.iter().filter(|path| missing_after.contains(path)).cloned().collect();
    let only = |paths: &[String]| -> Vec<String> { paths.iter().filter(|path| !both.contains(path)).cloned().collect() };
    let mut notices = vec![];
    for (paths, side, shown) in [(only(&missing_before), before, "added"), (only(&missing_after), after, "removed")] {
        for group in missing(&paths) {
            notices.push(format!(
                "{} at {}, so {} show as {shown}.",
                group.clause(),
                revision_name(side),
                group.contents()
            ));
        }
    }
    for group in missing(&both) {
        notices.push(format!(
            "{} at {} or {}, so there is nothing of {} to compare.",
            group.clause(),
            revision_name(before),
            revision_name(after),
            group.it()
        ));
    }
    notices
}

/// The notice for an extraction whose revision lacks declared inputs: when it
/// has nothing to show, that the projection has nothing to show there.
pub fn missing_input_notice(document: &Value) -> Option<String> {
    let groups = missing(&missing_inputs(document));
    if groups.is_empty() {
        return None;
    }
    let revision = revision_name(document);
    let empty = document["extraction"]["entities"].as_array().is_none_or(Vec::is_empty);
    Some(if empty {
        format!(
            "Projection {} has nothing to show at {revision}: {} there.",
            crate::runtime::code(document["projection"]["id"].as_str().unwrap_or_default()),
            groups.iter().map(Missing::clause).collect::<Vec<_>>().join(" and ")
        )
    } else {
        groups
            .iter()
            .map(|group| format!("{} at {revision}, so {} aren't shown.", group.clause(), group.contents()))
            .collect::<Vec<_>>()
            .join(" ")
    })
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
}
