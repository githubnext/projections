//! The built-in extractor a definition names: as a string that is its ID, or, when a Starlark script composes it
//! (experimental, decision 0100), as `{"builtin": "<id>", "script": "<path>"}`. Every lookup by the definition reads it
//! here, so a scripted definition's tools, network, relevance and configuration are its built-in's.

use serde_json::Value;

/// The ID of the built-in extractor `definition` runs, whether it names it or a script composes it: `None` for a
/// custom extractor.
pub fn builtin(definition: &Value) -> Option<&str> {
    let extractor = &definition["extractor"];
    extractor.as_str().or_else(|| extractor["builtin"].as_str())
}

/// Whether a Starlark script composes the built-in `definition` runs.
pub fn scripted_definition(definition: &Value) -> bool {
    definition["extractor"]["script"].is_string()
}

/// Whether the built-in `definition` runs (named, or composed by its script) requires trust with its inputs: for
/// `nuget-dependencies` and the other .NET built-ins, that it runs `dotnet` (a NuGet restore), which `projections doctor`
/// checks the toolchain for. It isn't whether any built-in runs a tool: `jpa-schema` runs Java without trust. It is the
/// built-in's own answer, leaving out the trust a script requires of its own.
pub fn builtin_requires_trust(definition: &Value) -> bool {
    builtin(definition)
        .and_then(crate::find)
        .is_some_and(|extractor| (extractor.requires_trust)(&definition["inputs"]))
}
