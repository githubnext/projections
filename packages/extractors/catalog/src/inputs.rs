//! A built-in extractor's inputs, checked when its definition loads, beyond the definition schema.

pub use projections_extractor_conventions::Problems;
use serde_json::Value;

/// Checks a built-in extractor's `inputs` when its definition loads, beyond the definition schema: its conventions
/// (`inputs.conventions`, docs/contracts/conventions.md), so an unknown convention or a removed CEL hook fails before
/// anything is extracted. Each problem names its pointer into the definition. A built-in that reads no conventions
/// rejects them.
pub fn check_inputs(id: &str, inputs: &Value) -> Result<(), Problems> {
    match id {
        projections_extractor_prisma_schema::ID => projections_extractor_prisma_schema::check_inputs(inputs),
        projections_extractor_go_orm_schema::ID => projections_extractor_go_orm_schema::check_inputs(inputs),
        _ if crate::exists(id) && inputs.get(projections_extractor_conventions::constants::INPUT).is_some() => {
            let mut problems = Problems::default();
            problems.push(
                &projections_extractor_conventions::root(),
                format!("`{id}` reads no conventions yet; built-ins adopt them one at a time (docs/contracts/conventions.md)"),
            );
            Err(problems)
        }
        _ => Ok(()),
    }
}
