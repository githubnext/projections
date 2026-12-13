use serde_json::Value;

/// Whether an extractor can execute ecosystem tools or repository code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    None,
    WhenExecutingTools,
}

impl Trust {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::WhenExecutingTools => "when-executing-tools",
        }
    }
}

/// What an extractor needs of the examined revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Only file reads through the [`crate::Context`] (`files`, `entry`,
    /// `read_source`): the runner may serve them from Git objects, with nothing
    /// on disk, and enforce a scope.
    Files,
    /// A directory holding the revision, for tools that read it themselves.
    Checkout,
}

impl Access {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Checkout => "checkout",
        }
    }
}

/// How reproducible an extractor's output is, like a test's: declared and
/// descriptive, never enforced. `projections check` measures it by rerunning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Determinism {
    /// A function of the revision's files alone: the same tree always gives the
    /// same extraction, so it is cached by tree and a rerun must match.
    Pure,
    /// The files plus the toolchain and installed dependencies: reproducible
    /// within one environment, so it is cached only within the same environment
    /// fingerprint. The default for custom extractors.
    Environmental,
    /// Live or varying data, such as timings or coverage: each run is an
    /// observation, never reused silently.
    Observed,
}

impl Determinism {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pure => "pure",
            Self::Environmental => "environmental",
            Self::Observed => "observed",
        }
    }

    /// The class named `value`.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pure" => Some(Self::Pure),
            "environmental" => Some(Self::Environmental),
            "observed" => Some(Self::Observed),
            _ => None,
        }
    }
}

/// The catalog entry an extractor publishes about itself.
#[derive(Clone, Debug)]
pub struct Descriptor {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub schema: &'static str,
    pub renderer: &'static str,
    pub trust: Trust,
    /// Whether it only reads files through the Context, or needs a checkout.
    pub access: Access,
    /// How reproducible its output is.
    pub determinism: Determinism,
    /// Input name to human-readable description.
    pub inputs: Value,
    /// Inputs written into a newly initialized definition, if any.
    pub template_inputs: Option<Value>,
    /// `execution` settings written into a newly initialized or proposed
    /// definition, if any: for example the environment variables it needs.
    pub template_execution: Option<Value>,
    /// Repository-relative glob patterns (`*` within a path segment, `**/`
    /// any directories) whose matching files mean the extractor may apply,
    /// so `projections explore` can propose it. Empty: never proposed.
    pub detects: &'static [&'static str],
}

/// A program a built-in extractor runs, which Projections never installs: `projections doctor` and
/// `projections explore` say when it isn't there, before an extraction fails to start it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// What the extractor runs: a name it finds on `PATH`, or a path from the project.
    pub program: String,
    /// How to install it, in a clause: `install Terraform (https://…)`.
    pub install: &'static str,
    /// The input that names another program instead, if any (`terraformPath`).
    pub input: Option<&'static str>,
    /// A variable naming a directory whose `bin` holds the program, which the extractor runs
    /// instead of the one on `PATH` when its definition grants the variable (`JAVA_HOME`).
    pub home: Option<&'static str>,
    /// Where the extractor runs it, from the project, when not the project's root: a relative
    /// `program` (`./bin/indexer`) is found from there.
    pub directory: Option<String>,
    /// Other names the extractor runs when `program` isn't installed, in order (`python` and `py` for `python3`): it
    /// is missing only when none of them is.
    pub alternatives: Vec<String>,
}

impl Program {
    /// `program`, or the one `inputs` names in `input` when it names one: installed as `install` says.
    pub fn named(inputs: &Value, input: &'static str, program: &str, install: &'static str) -> Self {
        let program = inputs.get(input).and_then(Value::as_str).unwrap_or(program);
        Self {
            program: program.to_owned(),
            install,
            input: Some(input),
            home: None,
            directory: None,
            alternatives: Vec::new(),
        }
    }

    /// `program`, which no input names: installed as `install` says.
    pub fn fixed(program: &str, install: &'static str) -> Self {
        Self {
            program: program.to_owned(),
            install,
            input: None,
            home: None,
            directory: None,
            alternatives: Vec::new(),
        }
    }

    /// This program, or when it isn't installed the first of `alternatives` that is.
    #[must_use]
    pub fn or(self, alternatives: &[&str]) -> Self {
        Self {
            alternatives: alternatives.iter().map(|name| (*name).to_owned()).collect(),
            ..self
        }
    }

    /// This program, run from `directory` (from the project) when one is given.
    #[must_use]
    pub fn from(self, directory: Option<&str>) -> Self {
        let directory = directory.filter(|directory| !directory.is_empty() && *directory != ".");
        Self {
            directory: directory.map(str::to_owned),
            ..self
        }
    }
}
