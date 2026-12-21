//! Running a composition: the bean model of the application a definition selects, drawn by stages into the extraction.

use crate::container::Container;
use crate::failure::failing;
use crate::helper::analyze;
use crate::model::Model;
use crate::options::Options;
use crate::pipeline::Pipeline;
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

/// The extraction `pipeline` draw of `model`, read with `options`: the built-in's, for [`crate::defaults`]. Each item
/// needs an ID and a kind.
pub fn compose(model: Model, options: Options, pipeline: &Pipeline) -> Result<Value> {
    pipeline.check()?;
    let mut container = Container::new(model, options);
    for stage in &pipeline.0 {
        stage.run(&mut container)?;
    }
    exported(container.extraction(), SCHEMA)
}

/// The extraction `pipeline` make of the application the definition `cx` runs selects, declaring [`VOCABULARY`]. A
/// pre-exported `inputs.snapshot` is the extraction as it is, without the stages. A revision without the declared
/// snapshot or project (before it was added) has no beans.
pub fn extract(cx: &Context, pipeline: Pipeline) -> Result<Value> {
    pipeline.check()?;
    let mut extraction = extraction(cx, &pipeline)?;
    extraction["vocabularies"] = json!([VOCABULARY]);
    Ok(extraction)
}

fn extraction(cx: &Context, pipeline: &Pipeline) -> Result<Value> {
    let (root, d) = (cx.root(), cx.definition());
    let absent = || Ok(projections_extractor_sdk::extraction(SCHEMA, vec![], vec![], None));
    if d["inputs"].get("snapshot").is_some() {
        let snapshot = input(d, "snapshot", None).map_err(|error| {
            failing(
                "inputs.snapshot isn't a file: set it to the bean snapshot's path, relative to the project",
                None,
                error,
            )
        })?;
        if !cx.subject_exists(snapshot)? {
            return absent();
        }
        return read_json(root, snapshot)
            .and_then(|value| exported(value, SCHEMA))
            .map_err(|error| {
                failing(
                    "The bean snapshot can't be read: fix the file inputs.snapshot names, or export it again",
                    Some(snapshot),
                    error,
                )
            });
    }
    // The main method, the build and every bean's construction are repository code.
    cx.require_trust()?;
    let Some(options) = Options::read(cx)? else {
        return absent();
    };
    let model = analyze(cx, &options)?;
    compose(model, options, pipeline)
}

/// Runs `pipeline` as an extractor process: reads the request on stdin and writes the extraction on stdout (see
/// [`projections_extractor_sdk::main`]). An extension's `main` is `main(defaults()` with stages of its own`)`.
pub fn main(pipeline: Pipeline) -> ExitCode {
    projections_extractor_sdk::main(EXTRACTOR, |cx| extract(cx, pipeline))
}
