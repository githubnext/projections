//! The guarantees family (decision 0231): a guarantee's value, or a pipeline whose stages need and give guarantees.

use anyhow::{Context as _, Result, bail, ensure};
use projections_extractor_sdk::pipeline::{self, Plain};
use serde_json::Value;

/// A guarantees case's state: the names of the stages that ran.
type Stage = pipeline::Stage<Plain<Vec<String>>>;
type Pipeline = pipeline::Pipeline<Plain<Vec<String>>>;

/// The guarantee whose value is `value`, as the stage `spec` gives or needs it: checked when the stage's `checks` name
/// the stage whose having run makes it hold.
fn guarantee(spec: &Value, value: &str) -> Result<pipeline::Guarantee<Plain<Vec<String>>>> {
    let (extractor, name) = value
        .split_once("/guarantee/")
        .with_context(|| format!("{value} isn't a guarantee's value"))?;
    let guarantee = pipeline::Guarantee::try_new(extractor, name)?;
    Ok(match spec["checks"][value].as_str() {
        Some(stage) => {
            let stage = stage.to_owned();
            guarantee.checked(move |ran: &Vec<String>| ran.contains(&stage))
        }
        None => guarantee,
    })
}

/// A guarantees case: a guarantee's value, or a pipeline whose stages need and give guarantees, composed, then
/// checked or run as a composition case is.
pub fn answer(case: &Value) -> Result<Value> {
    if let Some(parts) = case.get("guarantee") {
        let part = |at: usize| parts[at].as_str().unwrap_or_default();
        let guarantee = pipeline::Guarantee::<Plain<Vec<String>>>::try_new(part(0), part(1))?;
        return Ok(Value::from(guarantee.value()));
    }
    let stage = |spec: &Value| -> Result<Stage> {
        let name = spec.as_str().or_else(|| spec["name"].as_str()).unwrap_or_default().to_owned();
        let named = name.clone();
        let mut stage = Stage::new(&name, move |ran: &mut Vec<String>| {
            ensure!(named != "fails", "the stage `fails` ran");
            ran.push(named.clone());
            Ok(())
        });
        for value in spec["gives"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            stage = stage.gives(&guarantee(spec, value)?);
        }
        for value in spec["needs"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            stage = stage.needs(&guarantee(spec, value)?);
        }
        Ok(stage)
    };
    let stages = |value: &Value| -> Result<Vec<Stage>> { value.as_array().into_iter().flatten().map(stage).collect() };
    let mut pipeline = Pipeline::from(stages(&case["stages"])?);
    for operation in case["operations"].as_array().into_iter().flatten() {
        let name = operation[1].as_str().unwrap_or_default();
        pipeline = match operation[0].as_str().unwrap_or_default() {
            "before" => pipeline.before(name, stages(&operation[2])?),
            "after" => pipeline.after(name, stages(&operation[2])?),
            "replace" => pipeline.replace(name, stage(&operation[2])?),
            "without" => pipeline.without(name),
            other => bail!("no operation {other}"),
        };
    }
    if case["run"].as_bool().unwrap_or_default() {
        let mut ran = Vec::new();
        pipeline.run(&mut ran)?;
        return Ok(Value::from(ran));
    }
    pipeline.check()?;
    Ok(Value::from(pipeline.names()))
}
