//! `list`: the projections a revision defines and, for the working tree, the
//! built-in ones that apply to the repository but aren't defined yet, so the
//! list says what there is to look at before anything is written.

use std::{
    collections::BTreeMap,
    io::{self, Write},
    path::Path,
};

use anyhow::Result;
use clap::Args;
use serde_json::{Value, json};

use super::{install_cancellation, output, reported};
use crate::{render, runtime::Runner, workspace};

/// The per-file built-ins of one extractor (a workflow each, say) listed as text before the rest are counted.
const PER_EXTRACTOR_SHOWN: usize = 5;

/// The largest JSON document `list --json` prints.
const MAX_JSON_BYTES: usize = 32 * 1024 * 1024;

#[derive(Args)]
pub struct List {
    /// The revision whose definitions to list
    #[arg(long, default_value = "working-tree")]
    pub revision: String,
    /// Print the JSON document instead of text
    #[arg(long)]
    pub json: bool,
}

/// The built-in projections explore proposes for the working tree whose IDs aren't `listed` (defined, validly or not):
/// none for another revision, which explore doesn't read, or where explore can't (a bare repository).
fn built_ins(runner: &Runner, revision: &str, listed: &[&Value]) -> Option<Vec<Value>> {
    if revision != "working-tree" {
        return None;
    }
    let root = runner.repository_root().ok()?;
    let candidates = match crate::explore::candidates(runner, &root) {
        Ok(candidates) => candidates,
        Err(error) => {
            // The repository's own projections are still listed.
            eprintln!("projections: built-in projections not listed: {error:#}");
            return None;
        }
    };
    Some(
        candidates
            .into_iter()
            .filter(|candidate| candidate["adopted"].is_null())
            .filter(|candidate| !listed.contains(&&candidate["id"]))
            .collect(),
    )
}

pub fn list(directory: &Path, args: List) -> Result<()> {
    let runner = Runner::at_checkout(directory.to_path_buf(), false);
    install_cancellation(&runner)?;
    let mut value = runner.list(&args.revision)?;
    let defaults = args.revision == "working-tree" && !workspace::authored(&runner.repository_root()?);
    value["defaults"] = json!(defaults);
    let invalid = value["invalid"].as_array().cloned().unwrap_or_default();
    let projections = value["projections"].as_array().cloned().unwrap_or_default();
    let listed: Vec<&Value> = projections.iter().chain(&invalid).map(|item| &item["id"]).collect();
    let built_ins = built_ins(&runner, &args.revision, &listed);
    if let Some(built_ins) = &built_ins {
        value["builtIns"] = json!(built_ins);
    }
    // Invalid definition files are listed with their diagnostics, beside the valid ones, and fail the command.
    let failure = || {
        format!(
            "{} definition file{} invalid",
            invalid.len(),
            if invalid.len() == 1 { " is" } else { "s are" }
        )
    };
    if args.json {
        output(&value, None, MAX_JSON_BYTES)?;
        return reported(invalid.is_empty(), failure);
    }
    let mut text = defined_text(&value, defaults, &invalid);
    let nothing_listed = projections.is_empty() && invalid.is_empty();
    text.push_str(&built_ins_text(built_ins.as_deref(), defaults, nothing_listed));
    io::stdout().lock().write_all(text.as_bytes())?;
    reported(invalid.is_empty(), failure)
}

/// The projections the revision defines (or the built-in defaults standing in), and its invalid definition files.
fn defined_text(value: &Value, defaults: bool, invalid: &[Value]) -> String {
    let projections = value["projections"].as_array().cloned().unwrap_or_default();
    if defaults && projections.is_empty() && invalid.is_empty() {
        return "This repository defines no projections yet.\n".to_owned();
    }
    let mut text = if defaults {
        "This repository defines no projections yet, so the built-in defaults apply. Make one with projections init <id>.\n".to_owned()
    } else {
        String::new()
    };
    text.push_str(&format!(
        "Projections at {}:\n",
        render::revision(&json!({"provenance": {"revision": value["revision"]}}))
    ));
    for projection in &projections {
        let renderer = &projection["renderer"];
        let mut notes = vec![format!(
            "renderer {}",
            renderer
                .as_str()
                .or(renderer["bundle"].as_str())
                .or(renderer["source"].as_str())
                .unwrap_or_default()
        )];
        if projection["source"] == "default" {
            notes.push("built-in default".to_owned());
        }
        if crate::extractors::requires_trust(&projection["definition"]) {
            notes.push("runs repository code".to_owned());
        }
        if Runner::renderer_requires_trust(&projection["definition"]) {
            notes.push("its custom renderer is repository code".to_owned());
        }
        text.push_str(&format!(
            "  {}: {} ({})\n",
            projection["id"].as_str().unwrap_or_default(),
            projection["title"].as_str().unwrap_or_default(),
            notes.join("; ")
        ));
    }
    for failure in invalid {
        text.push_str(&format!(
            "  {}: invalid: {}\n",
            failure["id"].as_str().unwrap_or("?"),
            crate::runtime::invalid_summary(failure)
        ));
    }
    text
}

/// How to see a built-in before adopting it: the viewer shows explore's candidates while the repository defines
/// none of its own, and otherwise only what it defines.
fn see_one(defaults: bool) -> &'static str {
    if defaults {
        "show one in the viewer with projections view show -p <id>"
    } else {
        "draw one with projections show -p <id> --png FILE"
    }
}

/// Whether to say that no built-in applies: explore found none (it didn't fail) and nothing else is listed.
fn none_apply(built_ins: Option<&[Value]>, nothing_listed: bool) -> bool {
    nothing_listed && built_ins.is_some_and(<[Value]>::is_empty)
}

/// The built-in projections that apply but aren't defined, as text: a few per extractor, the rest counted. `None` when
/// they weren't looked for, or couldn't be.
fn built_ins_text(built_ins: Option<&[Value]>, defaults: bool, nothing_listed: bool) -> String {
    if none_apply(built_ins, nothing_listed) {
        return "No built-in projection applies to this repository. Make one with projections init <id>.\n".to_owned();
    }
    let built_ins = built_ins.unwrap_or_default();
    if built_ins.is_empty() {
        return String::new();
    }
    let mut text = format!(
        "Built-in projections that apply here and aren't defined yet ({}; keep one with projections adopt <id>; projections explore --list says more):\n",
        see_one(defaults)
    );
    let mut shown = BTreeMap::<&str, usize>::new();
    let mut hidden = BTreeMap::<&str, usize>::new();
    for candidate in built_ins {
        let extractor = candidate["extractor"].as_str().unwrap_or_default();
        let count = shown.entry(extractor).or_default();
        *count += 1;
        if *count > PER_EXTRACTOR_SHOWN {
            *hidden.entry(extractor).or_default() += 1;
            continue;
        }
        let mut notes = vec![
            format!("built-in extractor {extractor}"),
            format!("renderer {}", candidate["renderer"].as_str().unwrap_or_default()),
            crate::explore::basis_text(candidate),
        ];
        if crate::extractors::requires_trust(&candidate["definition"]) {
            notes.push("runs repository code".to_owned());
        }
        if candidate["needs"].as_array().is_some_and(|needs| !needs.is_empty()) {
            notes.push("needs setup first".to_owned());
        }
        text.push_str(&format!(
            "  {}: {} ({})\n",
            candidate["id"].as_str().unwrap_or_default(),
            candidate["title"].as_str().unwrap_or_default(),
            notes.join("; ")
        ));
    }
    for (extractor, count) in hidden {
        text.push_str(&format!("  …and {count} more from {extractor}\n"));
    }
    text
}
