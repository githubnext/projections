//! The built-in's conventions (`inputs.conventions`, `docs/contracts/conventions.md`): the shared database `naming`
//! convention for the tables the ORM names, as GORM's `NamingStrategy{TablePrefix}` does. A naming function of the
//! team's own is a stage in its own extractor. A table a `TableName()` method names keeps its name.
//!
//! The convention builds a stage this library exports ([`tables`]), so a team that outgrows it moves it into a custom
//! extractor of its own without changing the extraction. [`STAGE_CONVENTIONS`](crate::STAGE_CONVENTIONS), in the
//! default composition, runs the definition's.

use crate::{Database, Stage};
use anyhow::Result;
use projections_extractor_conventions::constants::{COLUMNS, NAMING, TABLES};
pub use projections_extractor_conventions::naming::Rule;
use projections_extractor_conventions::naming::{self, Targets};
use projections_extractor_conventions::{Unread, pointer, root};

pub use projections_extractor_conventions::Problems;
pub use projections_extractor_conventions::naming::Case;

/// The extractor whose conventions these are, which messages name.
const EXTRACTOR: &str = crate::EXTRACTOR;

/// The sections the built-in reads.
pub const SECTIONS: [&str; 1] = [NAMING];

/// The naming rules it applies: tables only, so far.
pub const TARGETS: Targets<'static> = Targets {
    read: &[TABLES],
    unread: &[Unread {
        section: COLUMNS,
        reason: "`go-orm-schema` applies `naming` to tables only: its columns are named by their tags or the ORM's own naming",
    }],
};

/// The name of the stage the `naming.tables` convention builds.
pub const STAGE_TABLES: &str = "go-orm-schema/conventions.naming.tables";

/// The definition's table naming rule, read and checked: none without one, else every problem, each at its pointer
/// into the definition.
pub fn read(inputs: &serde_json::Value) -> Result<Option<Rule>, Problems> {
    let mut problems = Problems::default();
    let mut rule = None;
    if let Some(sections) = projections_extractor_conventions::sections(inputs, EXTRACTOR, &SECTIONS, &[], &mut problems)
        && let Some(section) = sections.get(NAMING)
    {
        rule = naming::read(section, &pointer(&root(), NAMING), &TARGETS, &mut problems).tables;
    }
    problems.or(rule)
}

/// Checks the definition's conventions when it loads: `Err` names every problem.
pub fn check(inputs: &serde_json::Value) -> Result<(), Problems> {
    read(inputs).map(|_| ())
}

/// The stage the `naming.tables` convention builds: every table the ORM names is named by `rule`, given the ORM's name
/// for it. A table its `TableName()` names keeps its name.
pub fn tables(rule: Rule) -> Stage {
    Stage::new(STAGE_TABLES, move |database| apply(&rule, database))
}

/// The stage of a table naming convention: the ORM's name, in `case` if one is given, between `prefix` and
/// `suffix`. GORM's `NamingStrategy{TablePrefix: "shop_"}` is `table_prefix("shop_", "", None)`.
pub fn table_prefix(prefix: &str, suffix: &str, case: Option<Case>) -> Stage {
    tables(Rule {
        prefix: prefix.to_owned(),
        suffix: suffix.to_owned(),
        case,
    })
}

/// The conventions stage of the default pipeline ([`crate::conventions()`]): the definition's table naming rule `rule`
/// ([`crate::Options::naming`]), applied.
pub(crate) fn run(rule: Option<&Rule>, database: &mut Database) -> Result<()> {
    match rule {
        Some(rule) => apply(rule, database),
        None => Ok(()),
    }
}

/// Applies `rule`, checked first as the definition's is ([`Rule::check`]).
fn apply(rule: &Rule, database: &mut Database) -> Result<()> {
    rule.check(&pointer(&pointer(&root(), NAMING), TABLES))
        .map_err(|problems| anyhow::Error::from(problems.invalid()))?;
    for model in database.models.iter_mut().filter(|model| !model.named) {
        model.table = rule.apply(&model.table);
    }
    Ok(())
}
