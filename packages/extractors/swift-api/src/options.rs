//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{input, strings, text};
use serde_json::{Value, json};

/// Where the symbol graphs come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Graphs {
    /// `inputs.symbolGraphPath` as written: a directory of symbol graphs the revision holds.
    Imported(String),
    /// `swift package dump-symbol-graph` for the package, run with trust: the Swift executable `inputs.swiftPath`
    /// (default `swift`), building in `inputs.scratchPath` (relative to the package), else a private directory.
    Dumped { swift: String, scratch: Option<String> },
}

/// The built-in's inputs, the part [`crate::graphs_stage`] takes. The default dumps the graphs of the package at the
/// repository's root and reads its library products' modules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.packagePath` as written: the package's directory, relative to the repository; `"."` for its root.
    pub package: String,
    /// Where the symbol graphs come from.
    pub graphs: Graphs,
    /// `inputs.modules`: the modules whose declarations are the API; `None` reads the imported graphs' modules, or the
    /// package's library products' targets.
    pub modules: Option<Vec<String>>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            package: ".".to_owned(),
            graphs: Graphs::Dumped {
                swift: "swift".to_owned(),
                scratch: None,
            },
            modules: None,
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one:
/// `inputs.packagePath`, `inputs.symbolGraphPath`, `inputs.modules`, then, without imported graphs, `inputs.swiftPath`
/// and `inputs.scratchPath`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let imported = inputs.get("symbolGraphPath").is_some();
    let package = input(definition, "packagePath", Some("."))?.to_owned();
    let symbol_graphs = imported
        .then(|| input(definition, "symbolGraphPath", None).map(str::to_owned))
        .transpose()?;
    let modules = inputs.get("modules").map(|value| strings(value, "inputs.modules")).transpose()?;
    let graphs = match symbol_graphs {
        Some(path) => Graphs::Imported(path),
        None => Graphs::Dumped {
            swift: input(definition, "swiftPath", Some("swift"))?.to_owned(),
            scratch: inputs
                .get("scratchPath")
                .map(|_| input(definition, "scratchPath", None).map(str::to_owned))
                .transpose()?,
        },
    };
    let options = Options { package, graphs, modules };
    check(&options.package, &options.graphs, options.modules.as_deref())?;
    Ok(options)
}

/// That the package, the graphs' source and the modules are what their inputs must be: each path, program and module a
/// nonempty string without NULs. The graphs stage checks them so too.
pub(crate) fn check(package: &str, graphs: &Graphs, modules: Option<&[String]>) -> Result<()> {
    let nonempty = |value: &str, label: &str| text(&json!(value), label).map(|_| ());
    nonempty(package, "inputs.packagePath")?;
    if let Graphs::Imported(path) = graphs {
        nonempty(path, "inputs.symbolGraphPath")?;
    }
    for module in modules.unwrap_or_default() {
        nonempty(module, "inputs.modules")?;
    }
    if let Graphs::Dumped { swift, scratch } = graphs {
        nonempty(swift, "inputs.swiftPath")?;
        if let Some(scratch) = scratch {
            nonempty(scratch, "inputs.scratchPath")?;
        }
    }
    Ok(())
}
