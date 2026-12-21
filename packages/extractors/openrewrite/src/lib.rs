//! The core of the `openrewrite-data-tables` built-in, public so a team composes its own conventions on top of it
//! rather than fork it: the OpenRewrite data tables a project's own OpenRewrite or Moderne run produced (`TypeUses`,
//! `MethodCalls` and `DependenciesInUse`, exported as CSV), read from the revision's files: which external packages
//! (or types) each source file uses, grouped in its build module, and each build project's resolved dependencies. It
//! runs nothing: no JVM, no build, no download. The tables carry OpenRewrite's type attribution, so a call through a
//! static import is attributed to the type that declares it.
//!
//! The model is OpenRewrite's own: [`parse`] reads a CSV file as OpenRewrite exports it, [`read`] reads one of the
//! [`Table`]s the built-in knows, [`table_paths`] finds them (the latest run's, when runs pile up), and [`uses`] and
//! [`dependencies`] draw them into a [`Graph`].
//!
//! The built-in is [`defaults`], a composition of named stages over a [`Database`]: [`STAGE_TABLES`] finds and reads
//! the tables, keeping the other CSV files beside them in [`Database::beside`], [`STAGE_USES`] draws each source file's
//! uses and [`STAGE_DEPENDENCIES`] each build project's dependencies. A team's conventions are stages of its own: one
//! after [`STAGE_USES`] can read the data table its own recipe exports and draw what it says about each source file.
//! [`main`] runs a composition as an extractor.
//!
//! ```no_run
//! use projections_extractor_openrewrite::{STAGE_USES, Stage, defaults};
//!
//! fn main() -> std::process::ExitCode {
//!     // The team's platform libraries are its own packages, `com.example.platform`.
//!     let platform = Stage::new("platform", |database| {
//!         for entity in database.graph.entities.values_mut() {
//!             let package = entity["label"].as_str().unwrap_or_default();
//!             if entity["kind"] == "package" && package.starts_with("com.example.platform") {
//!                 entity["data"]["platform"] = true.into();
//!             }
//!         }
//!         Ok(())
//!     });
//!     projections_extractor_openrewrite::main(defaults().after(STAGE_USES, [platform]))
//! }
//! ```

mod csv;
mod failure;
mod graph;
mod pipeline;
mod runs;
mod tables;

pub use csv::{Csv, comments, parse};
pub use graph::{
    Detail, Graph, Options, build, dependencies, kept, module_of, package_of, project_source, simple_name, source_id, source_set,
    type_name, uses,
};
pub use pipeline::{Databases, Pipeline, STAGE_DEPENDENCIES, STAGE_TABLES, STAGE_USES, Stage, defaults};
pub use runs::{newest_run, one_run_per_build, parent};
pub use tables::{Read, Table, identify, read};

pub(crate) use projections_extractor_sdk::basename;

use anyhow::{Result, anyhow};
use failure::failing;
use projections_extractor_sdk::{Context, Diagnostic, extraction, fail, object, strings, text};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

/// The built-in's name, which [`main`] reports its failures under.
pub const EXTRACTOR: &str = "openrewrite-data-tables";

/// The schema every extraction has.
pub const SCHEMA: &str = "graph/v0";

/// The limitation listed when some build projects match no module directory.
pub const UNPLACED: &str = "Some build projects matched no module directory, so they are drawn outside the modules: map their names to directories in inputs.projects.";

/// Whether `path` is a CSV file.
pub fn table_file(path: &str) -> bool {
    path.ends_with(".csv")
}

/// The CSV files to read: those `inputs.tables` names (directories' CSV files,
/// not their subdirectories'), or those named after a table this extractor
/// reads in the one directory that holds them. `None` when none of the declared
/// paths exists at this revision.
pub fn table_paths(cx: &Context, inputs: &Value, options: &Options) -> Result<Option<Vec<String>>> {
    let files = cx.files()?;
    let Some(declared) = inputs.get("tables") else {
        // A table's file is named after its class or its simple name, as `tables::identify` accepts.
        let named: BTreeSet<&str> = Table::ALL.iter().flat_map(|table| [table.name(), table.simple_name()]).collect();
        let mut found: Vec<&String> = files
            .iter()
            .filter(|file| basename(file).strip_suffix(".csv").is_some_and(|name| named.contains(name)))
            .collect();
        let directories: BTreeSet<&str> = found.iter().copied().map(|file| runs::parent(file)).collect();
        if directories.len() > 1 {
            // Each recipe run adds a timestamped directory, and they pile up
            // until the build directory is cleaned: the newest is the latest run's.
            let Some(newest) = runs::newest_run(&directories) else {
                return Err(fail(
                    "OpenRewrite data tables are in more than one directory, and they aren't timestamped runs in the same directory: set inputs.tables to the one to read",
                    Some(Diagnostic::new(format!(
                        "OpenRewrite data tables are in more than one directory ({})",
                        directories
                            .iter()
                            .map(|dir| if dir.is_empty() { "." } else { dir })
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))),
                ));
            };
            runs::one_run_per_build(cx, &found, newest, options)?;
            found.retain(|file| runs::parent(file) == newest);
        }
        if found.is_empty() {
            return Err(fail(
                "No OpenRewrite data tables were found: declare where the build writes them in execution.buildOutputs, or commit them and set inputs.tables to their directory",
                Some(Diagnostic::new(format!(
                    "No OpenRewrite data tables were found. Declare where your build writes them in execution.buildOutputs (such as target/rewrite/datatables/**/*.csv), or commit the CSV files your OpenRewrite run exported ({}) and set inputs.tables to their directory",
                    Table::ALL
                        .iter()
                        .map(|table| format!("{}.csv", table.name()))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))),
            ));
        }
        return Ok(Some(found.into_iter().cloned().collect()));
    };
    let declared = match declared {
        Value::String(_) => text(declared, "inputs.tables").map(|table| vec![table.to_owned()]),
        _ => strings(declared, "inputs.tables"),
    }
    .and_then(|declared| match declared.is_empty() {
        true => Err(anyhow!("inputs.tables must name at least one directory or .csv file")),
        false => Ok(declared),
    })
    .map_err(|error| {
        failing(
            "inputs.tables isn't a list of tables: set it to the directories or .csv files of OpenRewrite's data tables",
            None,
            error,
        )
    })?;
    let mut paths = BTreeSet::new();
    let mut any = false;
    for path in declared {
        let path = path.trim_start_matches("./").trim_end_matches('/').to_owned();
        if !cx.subject_exists(&path)? {
            continue;
        }
        any = true;
        if table_file(&path) && !cx.is_dir(&path)? {
            paths.insert(path);
            continue;
        }
        // List the directory from the repository's files, so a directory outside a
        // nested project (`../tables`) is read too; the paths stay project-relative.
        let directory = cx.repository_path(&path)?;
        let prefix = if directory.is_empty() {
            String::new()
        } else {
            format!("{directory}/")
        };
        for file in cx.repository_files()? {
            if let Some(name) = file.strip_prefix(&prefix)
                && !name.contains('/')
                && table_file(name)
            {
                paths.insert(if path.is_empty() || path == "." {
                    name.to_owned()
                } else {
                    format!("{path}/{name}")
                });
            }
        }
    }
    Ok(any.then(|| paths.into_iter().collect()))
}

/// The drawing options `inputs` declare (`detail`, `packages` and `projects`), for the repository's root.
pub fn options(inputs: &Value) -> Result<Options> {
    const DETAIL: &str = "inputs.detail isn't a level of detail: set it to package or type";
    let detail = match inputs.get("detail").map(|value| text(value, "inputs.detail")).transpose() {
        Ok(None | Some("package")) => Detail::Package,
        Ok(Some("type")) => Detail::Type,
        Ok(Some(other)) => return Err(failing(DETAIL, None, anyhow!("inputs.detail must be package or type, not {other}"))),
        Err(error) => return Err(failing(DETAIL, None, error)),
    };
    let packages = match inputs.get("packages") {
        None => Vec::new(),
        Some(value) => strings(value, "inputs.packages")
            .map_err(|error| {
                failing(
                    "inputs.packages isn't a list of packages: set it to the package prefixes to draw",
                    None,
                    error,
                )
            })?
            .into_iter()
            .map(|prefix| prefix.trim_end_matches(".*").trim_end_matches('.').to_owned())
            .collect(),
    };
    let mut projects = BTreeMap::new();
    if let Some(value) = inputs.get("projects") {
        let read = |projects: &mut BTreeMap<String, String>| -> Result<()> {
            for (name, directory) in object(value, "inputs.projects")? {
                projects.insert(name.clone(), text(directory, &format!("inputs.projects.{name}"))?.to_owned());
            }
            Ok(())
        };
        read(&mut projects).map_err(|error| {
            failing(
                "inputs.projects isn't a map of build projects to directories: fix the entry the first error names",
                None,
                error,
            )
        })?;
    }
    Ok(Options {
        detail,
        packages,
        projects,
        project: String::new(),
        root: String::new(),
    })
}

/// Where the tables' `sourceFile` paths start, repository-relative (empty for
/// the repository's root): `inputs.root`, relative to the project, else the
/// repository's root. OpenRewrite's Maven and Gradle plugins write each source
/// file's path relative to the Git repository's root, wherever the build
/// started, and Moderne's exports do too, so a definition in a subdirectory
/// reads them as they are; `root` is for tables whose paths start elsewhere.
pub fn source_root(cx: &Context, inputs: &Value) -> Result<String> {
    let Some(root) = inputs.get("root") else {
        return Ok(String::new());
    };
    text(root, "inputs.root")
        .and_then(|root| {
            cx.repository_path(root)
                .map_err(|error| anyhow!("inputs.root must stay within the repository: {error}"))
        })
        .map_err(|error| {
            failing(
                "inputs.root isn't a directory in the repository: set it to where the tables' source paths start, relative to the project",
                None,
                error,
            )
        })
}

/// The CSV files in the directories of `paths` (the tables' files, project-relative) but the tables `read`, sorted
/// and project-relative. Directories are compared repository-relative, so one outside the project (`../tables`), or
/// a path written with Windows separators, lists the same files.
fn beside(cx: &Context, paths: &[String], read: &[Read]) -> Result<Vec<String>> {
    let mut directories = BTreeSet::new();
    for path in paths {
        directories.insert(parent(&cx.repository_path(path)?).to_owned());
    }
    let mut tables = BTreeSet::new();
    for table in read {
        tables.insert(cx.repository_path(&table.path)?);
    }
    Ok(cx
        .repository_files()?
        .iter()
        .filter(|file| table_file(file) && directories.contains(parent(file)) && !tables.contains(*file))
        .map(|file| graph::relative_to(cx.project(), file))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect())
}

/// What stages share: the revision they read and the drawing options, the tables read and the other CSV files, and the
/// graph they draw.
pub struct Database<'c> {
    /// The extractor's context: the revision's files and the definition's inputs.
    pub cx: &'c Context,
    /// How the tables are drawn: the definition's inputs, its project and where the tables' source paths start.
    pub options: Options,
    /// Whether the tables are present at the revision, by [`STAGE_TABLES`]: `false` when none of the declared paths
    /// exists (before they were added), which extracts nothing.
    pub present: bool,
    /// The data tables the built-in knows, read, by [`STAGE_TABLES`].
    pub tables: Vec<Read>,
    /// The CSV files among the declared tables' files that aren't tables the built-in knows, by [`STAGE_TABLES`]: the
    /// extraction's `metadata.ignoredFiles`.
    pub ignored: Vec<String>,
    /// Every other CSV file in the directories the tables were read from, by [`STAGE_TABLES`], whether `inputs.tables`
    /// declares them or the latest run's were found: another recipe's data tables, say, exported beside them.
    pub beside: Vec<String>,
    /// The graph, by [`STAGE_USES`] and [`STAGE_DEPENDENCIES`].
    pub graph: Graph,
    /// More metadata of the extraction, beside its tables, missing tables, ignored files and what couldn't be placed.
    pub metadata: Map<String, Value>,
}

impl<'c> Database<'c> {
    /// What stages start from for the revision `cx` examines. Inputs that aren't valid fail.
    pub fn new(cx: &'c Context) -> Result<Self> {
        let inputs = &cx.definition()["inputs"];
        let options = Options {
            project: cx.project().to_owned(),
            root: source_root(cx, inputs)?,
            ..options(inputs)?
        };
        Ok(Database {
            cx,
            options,
            present: true,
            tables: vec![],
            ignored: vec![],
            beside: vec![],
            graph: Graph::default(),
            metadata: Map::new(),
        })
    }

    /// The tables stage: the tables `inputs.tables` names, or the latest run's, read. Files that aren't a table the
    /// built-in knows are ignored; when none is, it fails.
    pub fn read_tables(&mut self) -> Result<()> {
        let cx = self.cx;
        let Some(paths) = table_paths(cx, &cx.definition()["inputs"], &self.options)? else {
            self.present = false;
            return Ok(());
        };
        for path in &paths {
            let text = cx.read_source(path).map_err(|error| {
                failing(
                    "A data table can't be read: fix it, or leave it out of inputs.tables",
                    Some(path),
                    error,
                )
            })?;
            match read(path, &text)? {
                Some(table) => self.tables.push(table),
                None => self.ignored.push(path.clone()),
            }
        }
        self.beside = beside(cx, &paths, &self.tables)?;
        if self.tables.is_empty() {
            return Err(failing(
                "None of the files is an OpenRewrite data table this extractor reads: set inputs.tables to the tables it reads, as OpenRewrite exports them",
                None,
                anyhow!(
                    "None of {} is an OpenRewrite data table this extractor reads. It reads {}, identified by the `# @name` line OpenRewrite writes above the header, else by the file name",
                    if paths.is_empty() {
                        "the declared paths' files".to_owned()
                    } else {
                        paths.join(", ")
                    },
                    Table::ALL.iter().map(|table| table.name()).collect::<Vec<_>>().join(", ")
                ),
            ));
        }
        Ok(())
    }

    /// The uses stage: each source file's uses of packages (or types), inside its build module.
    pub fn draw_uses(&mut self) -> Result<()> {
        uses(&mut self.graph, &self.tables, &self.options);
        Ok(())
    }

    /// The dependencies stage: each build project's dependencies, inside its module.
    pub fn draw_dependencies(&mut self) -> Result<()> {
        dependencies(&mut self.graph, &self.tables, &self.options);
        Ok(())
    }

    /// The extraction: the graph, and the metadata.
    fn extraction(self) -> Value {
        let graph = self.graph;
        let (entities, relationships) = (graph.entities.into_values().collect(), graph.relationships.into_values().collect());
        if !self.present {
            return extraction(SCHEMA, entities, relationships, None);
        }
        let found: BTreeSet<Table> = self.tables.iter().map(|table| table.table).collect();
        let mut metadata = json!({
            "tables": self.tables.iter().map(|table| json!({"table": table.table.name(), "path": table.path})).collect::<Vec<_>>(),
            "missingTables": Table::ALL.iter().filter(|table| !found.contains(table)).map(|table| table.name()).collect::<Vec<_>>(),
            "ignoredFiles": self.ignored,
        });
        if !graph.unattributed.is_empty() {
            metadata["unattributedTypes"] = json!(graph.unattributed);
        }
        if !graph.unplaced.is_empty() {
            metadata["unplacedProjects"] = json!(graph.unplaced);
            metadata["limitations"] = json!([UNPLACED]);
        }
        if let Some(metadata) = metadata.as_object_mut() {
            metadata.extend(self.metadata);
        }
        // Present, also when the tables were found rather than declared.
        let mut extraction = extraction(SCHEMA, entities, relationships, Some(metadata));
        extraction["presence"] = json!("present");
        extraction
    }
}

/// The extraction `pipeline` make of the revision `cx` examines: the built-in's, for [`defaults`].
pub fn extract(cx: &Context, pipeline: Pipeline) -> Result<Value> {
    pipeline.check()?;
    let mut database = Database::new(cx)?;
    for stage in &pipeline.0 {
        stage.run(&mut database)?;
    }
    Ok(database.extraction())
}

/// Runs `pipeline` as an extractor process: reads the request on stdin and writes the extraction on stdout (see
/// [`projections_extractor_sdk::main`]).
pub fn main(pipeline: Pipeline) -> ExitCode {
    projections_extractor_sdk::main(EXTRACTOR, |cx| extract(cx, pipeline))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_inputs_and_rejects_invalid_ones() {
        let options = options(&json!({"detail": "type", "packages": ["org.junit.*", "org.mockito."],
            "projects": {"Larkspur Core": "larkspur-core"}}))
        .unwrap();
        assert_eq!(options.detail, Detail::Type);
        assert_eq!(options.packages, ["org.junit", "org.mockito"]);
        assert_eq!(options.projects["Larkspur Core"], "larkspur-core");
        assert!(super::options(&json!({"detail": "method"})).is_err());
        assert!(super::options(&json!({"projects": ["x"]})).is_err());
    }
}
