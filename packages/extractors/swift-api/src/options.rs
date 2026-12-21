//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, input, strings, text};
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
    let package = input(definition, "packagePath", Some("."))
        .map_err(|error| invalid(PACKAGE_PATH, &error))?
        .to_owned();
    let symbol_graphs = imported
        .then(|| input(definition, "symbolGraphPath", None).map(str::to_owned))
        .transpose()
        .map_err(|error| invalid(SYMBOL_GRAPH_PATH, &error))?;
    let modules = inputs
        .get("modules")
        .map(|value| strings(value, "inputs.modules"))
        .transpose()
        .map_err(|error| invalid(MODULES, &error))?;
    let graphs = match symbol_graphs {
        Some(path) => Graphs::Imported(path),
        None => Graphs::Dumped {
            swift: input(definition, "swiftPath", Some("swift"))
                .map_err(|error| invalid(SWIFT_PATH, &error))?
                .to_owned(),
            scratch: inputs
                .get("scratchPath")
                .map(|_| input(definition, "scratchPath", None).map(str::to_owned))
                .transpose()
                .map_err(|error| invalid(SCRATCH_PATH, &error))?,
        },
    };
    let options = Options { package, graphs, modules };
    check(&options.package, &options.graphs, options.modules.as_deref())?;
    Ok(options)
}

pub(crate) const PACKAGE_PATH: &str =
    "inputs.packagePath isn't a directory: set it to the package's directory, relative to the repository's root";
pub(crate) const SYMBOL_GRAPH_PATH: &str =
    "inputs.symbolGraphPath isn't a directory: set it to the directory holding the *.symbols.json symbol graphs, or leave it out";
pub(crate) const MODULES: &str = "inputs.modules isn't a list of module names: set it to the modules whose declarations are the API";
pub(crate) const SWIFT_PATH: &str = "inputs.swiftPath isn't a program: set it to the Swift executable, or leave it out to run swift";
pub(crate) const SCRATCH_PATH: &str =
    "inputs.scratchPath isn't a directory: set it to a build directory, relative to the package, or leave it out";

/// The failure of an input that isn't what it must be, for `summary` and `error`.
fn invalid(summary: &str, error: &anyhow::Error) -> anyhow::Error {
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
}

/// That the package, the graphs' source and the modules are what their inputs must be: each path, program and module a
/// nonempty string without NULs. The graphs stage checks them so too.
pub(crate) fn check(package: &str, graphs: &Graphs, modules: Option<&[String]>) -> Result<()> {
    let nonempty =
        |value: &str, label: &str, summary: &str| text(&json!(value), label).map(|_| ()).map_err(|error| invalid(summary, &error));
    nonempty(package, "inputs.packagePath", PACKAGE_PATH)?;
    if let Graphs::Imported(path) = graphs {
        nonempty(path, "inputs.symbolGraphPath", SYMBOL_GRAPH_PATH)?;
    }
    for module in modules.unwrap_or_default() {
        nonempty(module, "inputs.modules", MODULES)?;
    }
    if let Graphs::Dumped { swift, scratch } = graphs {
        nonempty(swift, "inputs.swiftPath", SWIFT_PATH)?;
        if let Some(scratch) = scratch {
            nonempty(scratch, "inputs.scratchPath", SCRATCH_PATH)?;
        }
    }
    Ok(())
}
