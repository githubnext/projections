//! The tools a built-in's stages run (experimental, decision 0100): a script composes stages, but never runs a tool
//! the definition's inputs don't name. The CLI checks a built-in's programs, declares and gates the network they
//! reach, runs prepare steps and keys the cache by the definition's inputs, before any script runs, so a stage that
//! runs a tool runs it as those inputs say.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail};

/// That the built-in's stage `stage`, made by a script's factory, runs no tool (`tool`, such as `cargo metadata`)
/// unless the definition's inputs run it the same way, else a reported failure that says to set them there. `runs`
/// says whether the factory's options run it, and `as_defined` whether they're the definition's own.
pub fn runs_as_defined(stage: &str, tool: &str, runs: bool, as_defined: bool) -> Result<()> {
    if runs && !as_defined {
        return Err(fail(
            format!(
                "The script's {stage} runs {tool} with options the definition's inputs don't name: set them in the \
                 definition's inputs, and pass the stage its `options`"
            ),
            Some(Diagnostic::new(format!(
                "The CLI checks the program, declares and gates its network and keys the cache by the definition's \
                 inputs, so {stage} runs {tool} only as they say"
            ))),
        ));
    }
    Ok(())
}
