use crate::{Database, Options};
use anyhow::{Result, bail};

/// Finds the migrations folder and reads its snapshots.
pub const STAGE_FILES: &str = "drizzle-schema/files";
/// Reconstructs the DDL rows for the latest migration.
pub const STAGE_ROWS: &str = "drizzle-schema/rows";
/// Builds the typed [`Schema`](crate::Schema) that custom stages can edit.
pub const STAGE_SCHEMA: &str = "drizzle-schema/schema";
/// Emits `database/v0` entities and relationships.
pub const STAGE_ENTITIES: &str = "drizzle-schema/entities";

type Run = dyn Fn(&mut Database) -> Result<()>;

pub struct Stage {
    pub name: String,
    run: Box<Run>,
    failure: Option<String>,
}

impl Stage {
    pub fn new(name: &str, run: impl Fn(&mut Database) -> Result<()> + 'static) -> Self {
        Stage {
            name: name.to_owned(),
            run: Box::new(run),
            failure: None,
        }
    }

    pub(crate) fn run(&self, database: &mut Database) -> Result<()> {
        (self.run)(database)
    }
}

#[derive(Default)]
pub struct Pipeline(pub Vec<Stage>);

impl Pipeline {
    fn index(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|stage| stage.failure.is_none() && stage.name == name)
    }

    fn missing(mut self, place: &str, name: &str) -> Self {
        if self.0.iter().any(|stage| stage.failure.is_some()) {
            return self;
        }
        let names: Vec<&str> = self.0.iter().map(|stage| stage.name.as_str()).collect();
        let failure = format!(
            "the pipeline was to run a stage {place} `{name}`, which it doesn't have; its stages are {}",
            names.join(", ")
        );
        let message = failure.clone();
        let stage = Stage::new(&format!("missing {name}"), move |_| bail!("{message}"));
        self.0.insert(
            0,
            Stage {
                failure: Some(failure),
                ..stage
            },
        );
        self
    }

    /// Reports the first missing stage before any input is read.
    pub fn check(&self) -> Result<()> {
        match self.0.iter().find_map(|stage| stage.failure.as_deref()) {
            Some(failure) => bail!("{failure}"),
            None => Ok(()),
        }
    }

    pub fn before(mut self, name: &str, add: impl IntoIterator<Item = Stage>) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("before", name);
        };
        self.0.splice(at..at, add);
        self
    }

    pub fn after(mut self, name: &str, add: impl IntoIterator<Item = Stage>) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("after", name);
        };
        self.0.splice(at + 1..at + 1, add);
        self
    }

    pub fn replace(mut self, name: &str, with: Stage) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("in place of", name);
        };
        self.0[at] = with;
        self
    }

    pub fn without(mut self, name: &str) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("without", name);
        };
        self.0.remove(at);
        self
    }
}

pub fn defaults(options: &Options) -> Pipeline {
    Pipeline(vec![
        files(options.out.clone(), options.config.clone()),
        rows(),
        schema(),
        entities(),
    ])
}

/// The files stage ([`STAGE_FILES`]): the migrations folder `out` names, else the one the config file `config`
/// names, else the one discovered ([`Options`]), and its snapshots.
pub fn files(out: Option<String>, config: Option<String>) -> Stage {
    Stage::new(STAGE_FILES, move |database| database.read_files(out.as_deref(), config.as_deref()))
}

/// The rows stage ([`STAGE_ROWS`]): the latest migration's DDL rows.
pub fn rows() -> Stage {
    Stage::new(STAGE_ROWS, |database| database.read_rows())
}

/// The schema stage ([`STAGE_SCHEMA`]): the typed [`Schema`](crate::Schema) custom stages can edit.
pub fn schema() -> Stage {
    Stage::new(STAGE_SCHEMA, |database| database.read_schema())
}

/// The entities stage ([`STAGE_ENTITIES`]): the `database/v0` entities and relationships.
pub fn entities() -> Stage {
    Stage::new(STAGE_ENTITIES, |database| database.draw())
}
