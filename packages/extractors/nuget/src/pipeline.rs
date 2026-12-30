//! Stages: the steps that turn a revision's NuGet assets into the extraction. [`defaults`] is the `nuget-dependencies`
//! built-in, made from the factories here; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::constants::{STAGE_ASSETS, STAGE_GRAPH, STAGE_LIMITATIONS};
use crate::{Assets, Dependencies, Options};
use projections_extractor_sdk::pipeline;

/// The family of [`Dependencies`] states, whatever context they borrow.
pub enum DependenciesFamily {}

impl pipeline::State for DependenciesFamily {
    type At<'c> = Dependencies<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<DependenciesFamily>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<DependenciesFamily>;

/// The assets stage ([`STAGE_ASSETS`]): the assets files `assets` names, or each project restored
/// ([`Options::assets`]).
pub fn assets(assets: Assets) -> Stage {
    Stage::new(STAGE_ASSETS, move |dependencies| dependencies.read_assets(&assets))
}

/// The graph stage ([`STAGE_GRAPH`]): the projects, their target frameworks and what each resolves.
pub fn graph() -> Stage {
    Stage::new(STAGE_GRAPH, |dependencies| {
        let drawn = dependencies.entities.len();
        dependencies.draw()?;
        // What the lockfile says is drawn as it says it, never as a number.
        if let Some(entities) = dependencies.entities.get_mut(drawn..) {
            projections_extractor_sdk::numbers::mark_data(entities);
        }
        Ok(())
    })
}

/// The limitations stage ([`STAGE_LIMITATIONS`]): how the assets were read, and each project the restore skipped.
pub fn limitations() -> Stage {
    Stage::new(STAGE_LIMITATIONS, |dependencies| {
        dependencies.limit();
        Ok(())
    })
}

/// The `nuget-dependencies` built-in: its stages, in order, the assets stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![assets(options.assets.clone()), graph(), limitations()])
}
