//! The core of the `terraform-modules` built-in, public so a team composes its own conventions on top of it rather than
//! fork it: the resources, data sources, module calls, variables, outputs and locals a repository's Terraform modules
//! declare in `.tf` files, and the references between them. Every directory with `.tf` files is a module: the root,
//! `modules/*`, examples and wrappers alike. Nothing runs: no Terraform, no providers, no network; the files are parsed
//! with `hcl-edit`. This is what the code declares, not what a plan would change (that is `terraform-infrastructure`).
//! See `docs/models/infrastructure-model.md`.
//!
//! The built-in is [`defaults`], a composition of named passes over a [`Database`]: [`PASS_FILES`] selects the `.tf`
//! files, [`PASS_CONFIGURATION`] reads them into modules and declarations, with the values of names that hold a secret
//! ([`Database::secret`]) replaced, and [`PASS_GRAPH`] draws them. A team's conventions are passes of its own: the names
//! its secrets go by are a rule it sets before [`PASS_CONFIGURATION`]; a change to the declarations read is a pass after
//! it, and an annotation of the entities one after [`PASS_GRAPH`] ([`entity_id`], [`module_id`]). [`main`] runs a
//! composition as an extractor.
//!
//! ```no_run
//! use projections_extractor_terraform_configuration::{PASS_CONFIGURATION, Pass, defaults, sensitive_name};
//! use std::rc::Rc;
//!
//! fn main() -> std::process::ExitCode {
//!     // A database DSN holds its password, though its name doesn't say so.
//!     let dsn = Pass::new("dsn", |database| {
//!         database.secret = Rc::new(|name| sensitive_name(name) || name.ends_with("_dsn"));
//!         Ok(())
//!     });
//!     projections_extractor_terraform_configuration::main(defaults().before(PASS_CONFIGURATION, [dsn]))
//! }
//! ```

mod configuration;
mod expressions;
mod graph;
mod passes;
mod references;
mod urls;
mod values;

pub use configuration::{Configuration, Declaration, Kind, Module, Use, configures_root, read};
pub use graph::{entity_id, graph, module_id};
pub use passes::{Databases, PASS_CONFIGURATION, PASS_FILES, PASS_GRAPH, Pass, Passes, defaults};
pub use values::{SENSITIVE, Secret, sensitive_name, values, written};

use anyhow::Result;
use projections_extractor_sdk::{Context, globs};
use serde_json::{Map, Value, json};
use std::process::ExitCode;
use std::rc::Rc;

/// The built-in's name, which [`main`] reports its failures under.
pub const EXTRACTOR: &str = "terraform-modules";

/// The vocabulary every extraction declares, defined in `docs/models/infrastructure-model.md`.
pub const VOCABULARY: &str = "infrastructure/v0";

/// Files never read: modules `terraform init` downloaded.
const DEFAULT_EXCLUDES: [&str; 1] = ["**/.terraform/**"];

/// What passes share: the revision they read, its `.tf` files, the rule for names that hold a secret, the modules read,
/// and the entities, relationships and metadata they draw.
pub struct Database<'c> {
    /// The extractor's context: the revision's files and the definition's inputs.
    pub cx: &'c Context,
    /// The `.tf` files to read, by [`PASS_FILES`].
    pub files: Vec<String>,
    /// Whether a name holds a secret, whose value written out in full is never copied: [`sensitive_name`] unless a
    /// pass changes it.
    pub secret: Rc<Secret>,
    /// The modules the files declare, by [`PASS_CONFIGURATION`].
    pub configuration: Configuration,
    /// The extraction's entities and relationships, by [`PASS_GRAPH`].
    pub entities: Vec<Value>,
    pub relationships: Vec<Value>,
    /// The extraction's metadata: its source, the modules, the references not resolved and the limitations, by
    /// [`PASS_GRAPH`], and any a pass adds.
    pub metadata: Map<String, Value>,
}

impl<'c> Database<'c> {
    /// What passes start from for the revision `cx` examines.
    pub fn new(cx: &'c Context) -> Self {
        Database {
            cx,
            files: vec![],
            secret: Rc::new(sensitive_name),
            configuration: Configuration::default(),
            entities: vec![],
            relationships: vec![],
            metadata: Map::new(),
        }
    }

    /// The files pass: the `.tf` files `inputs.include` selects (every one by default) but those `inputs.exclude` and
    /// `.terraform` directories hold.
    pub fn select_files(&mut self) -> Result<()> {
        let inputs = &self.cx.definition()["inputs"];
        let include = globs(inputs.get("include").filter(|value| !value.is_null()), "inputs.include")?;
        let mut exclude = globs(inputs.get("exclude").filter(|value| !value.is_null()), "inputs.exclude")?;
        exclude.extend(globs(Some(&json!(DEFAULT_EXCLUDES)), "default excludes")?);
        self.files = self
            .cx
            .files()?
            .iter()
            .filter(|file| file.ends_with(".tf"))
            .filter(|file| include.is_empty() || include.iter().any(|glob| glob.is_match(file)))
            .filter(|file| !exclude.iter().any(|glob| glob.is_match(file)))
            .cloned()
            .collect();
        Ok(())
    }

    /// The configuration pass: each module's declarations, their values as written but those of names that hold a
    /// secret, and their references.
    pub fn read_configuration(&mut self) -> Result<()> {
        let cx = self.cx;
        let files: Vec<&str> = self.files.iter().map(String::as_str).collect();
        self.configuration = read(&files, |file| cx.read_source(file), &*self.secret)?;
        Ok(())
    }

    /// The graph pass: each module and declaration, and the references between them.
    pub fn draw(&mut self) -> Result<()> {
        let mut drawn = graph(&self.configuration);
        for (key, items) in [("entities", &mut self.entities), ("relationships", &mut self.relationships)] {
            items.extend(drawn[key].as_array_mut().map(std::mem::take).unwrap_or_default());
        }
        if let Some(metadata) = drawn["metadata"].as_object_mut() {
            self.metadata.extend(std::mem::take(metadata));
        }
        Ok(())
    }
}

/// The extraction `passes` make of the revision `cx` examines: the built-in's, for [`defaults`].
pub fn extract(cx: &Context, passes: Passes) -> Result<Value> {
    passes.check()?;
    let mut database = Database::new(cx);
    for pass in &passes.0 {
        pass.run(&mut database)?;
    }
    let mut extraction = projections_extractor_sdk::extraction(
        "architecture/v0",
        database.entities,
        database.relationships,
        Some(Value::Object(database.metadata)),
    );
    extraction["vocabularies"] = json!([VOCABULARY]);
    // The repository is what it describes, so it is always present.
    extraction["presence"] = json!("present");
    Ok(extraction)
}

/// Runs `passes` as an extractor process: reads the request on stdin and writes the extraction on stdout (see
/// [`projections_extractor_sdk::main`]).
pub fn main(passes: Passes) -> ExitCode {
    projections_extractor_sdk::main(EXTRACTOR, |cx| extract(cx, passes))
}

#[cfg(test)]
mod tests;
