//! Running a composition: the bean model of the application a definition selects, drawn by passes into the extraction.

use crate::container::Container;
use crate::helper::analyze;
use crate::model::Model;
use crate::options::Options;
use crate::passes::Passes;
use anyhow::Result;
use projections_extractor_sdk::{Context, exported, input, read_json};
use serde_json::{Value, json};
use std::process::ExitCode;

/// The built-in's name, which [`main`] reports its failures under.
pub const EXTRACTOR: &str = "spring-di";

/// The schema every extraction has.
pub const SCHEMA: &str = "architecture/v0";

/// The vocabulary every extraction declares, defined in `docs/models/dependency-injection-model.md`.
pub const VOCABULARY: &str = "dependency-injection/v0";

/// The extraction `passes` draw of `model`, read with `options`: the built-in's, for [`crate::defaults`]. Each item
/// needs an ID and a kind.
pub fn compose(model: Model, options: Options, passes: &Passes) -> Result<Value> {
    passes.check()?;
    let mut container = Container::new(model, options);
    for pass in &passes.0 {
        pass.run(&mut container)?;
    }
    exported(container.extraction(), SCHEMA)
}

/// The extraction `passes` make of the application the definition `cx` runs selects, declaring [`VOCABULARY`]. A
/// pre-exported `inputs.snapshot` is the extraction as it is, without the passes. A revision without the declared
/// snapshot or project (before it was added) has no beans.
pub fn extract(cx: &Context, passes: Passes) -> Result<Value> {
    passes.check()?;
    let mut extraction = extraction(cx, &passes)?;
    extraction["vocabularies"] = json!([VOCABULARY]);
    Ok(extraction)
}

fn extraction(cx: &Context, passes: &Passes) -> Result<Value> {
    let (root, d) = (cx.root(), cx.definition());
    let absent = || Ok(projections_extractor_sdk::extraction(SCHEMA, vec![], vec![], None));
    if d["inputs"].get("snapshot").is_some() {
        let snapshot = input(d, "snapshot", None)?;
        if !cx.subject_exists(snapshot)? {
            return absent();
        }
        return exported(read_json(root, snapshot)?, SCHEMA);
    }
    // The main method, the build and every bean's construction are repository code.
    cx.require_trust()?;
    let Some(options) = Options::read(cx)? else {
        return absent();
    };
    let model = analyze(cx, &options)?;
    compose(model, options, passes)
}

/// Runs `passes` as an extractor process: reads the request on stdin and writes the extraction on stdout (see
/// [`projections_extractor_sdk::main`]). An extension's `main` is `main(defaults()` with passes of its own`)`.
pub fn main(passes: Passes) -> ExitCode {
    projections_extractor_sdk::main(EXTRACTOR, |cx| extract(cx, passes))
}
