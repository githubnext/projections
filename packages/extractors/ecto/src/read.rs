//! Ecto schema modules, read as Ecto's `schema` and `embedded_schema` macros
//! define them: the table, its primary key (`@primary_key`, or fields marked
//! `primary_key: true`), each field's column with its type and options,
//! `belongs_to` foreign-key columns (typed by `@foreign_key_type`),
//! `timestamps` (with `@timestamps_opts`), embeds, and the associations that
//! add no column. Nothing is compiled; attributes a `use`d module's
//! `__using__` sets are read from its source.

use projections_extractor_elixir_support::{Arg, Block, Expr, Kind};
use std::collections::BTreeMap;

/// A schema's primary key as `@primary_key` configures it.
#[derive(Clone, Debug, PartialEq)]
pub enum PrimaryKey {
    /// `@primary_key false`.
    None,
    /// `{name, type, options}`.
    Field {
        name: String,
        r#type: String,
        options: Vec<(String, String)>,
    },
}

/// The module attributes that configure the schemas after them.
#[derive(Clone, Debug, Default)]
pub struct Defaults {
    pub primary_key: Option<PrimaryKey>,
    pub foreign_key_type: Option<String>,
    pub timestamps: Vec<(String, String)>,
    pub prefix: Option<String>,
    /// The aliases a `__using__` macro's quoted code adds, short name to module.
    pub aliases: Vec<(String, String)>,
    /// The modules its quoted code uses in turn.
    pub uses: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Column {
    /// The column's name in the database: the field's `source:`, else its name.
    pub name: String,
    /// The schema field, when it isn't the column's name.
    pub field: Option<String>,
    /// The Ecto type as written: `:string`, `{:array, :string}`, `Ecto.Enum`, `embeds_one MyApp.Address`.
    pub r#type: String,
    pub primary_key: bool,
    pub default: Option<String>,
    /// `Ecto.Enum`'s values, as written.
    pub values: Option<String>,
    /// The association that defines it (`belongs_to :customer`).
    pub association: Option<String>,
    /// Its other options, as written.
    pub options: Vec<(String, String)>,
    /// The conditions it is declared under, as written (`if Mix.env() == :dev`, `within feature_flag`).
    pub conditions: Vec<String>,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AssociationKind {
    BelongsTo,
    HasOne,
    HasMany,
    ManyToMany,
    EmbedsOne,
    EmbedsMany,
}

impl AssociationKind {
    pub fn name(&self) -> &'static str {
        match self {
            AssociationKind::BelongsTo => "belongs_to",
            AssociationKind::HasOne => "has_one",
            AssociationKind::HasMany => "has_many",
            AssociationKind::ManyToMany => "many_to_many",
            AssociationKind::EmbedsOne => "embeds_one",
            AssociationKind::EmbedsMany => "embeds_many",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Association {
    pub kind: AssociationKind,
    pub name: String,
    /// The related schema module, with aliases expanded; `None` for `through:`.
    pub target: Option<String>,
    /// The foreign-key column: on this table for `belongs_to`, on the related one for `has_one` and `has_many`.
    pub foreign_key: Option<String>,
    /// The column the foreign key references, when `references:` names it.
    pub references: Option<String>,
    /// `many_to_many`'s `join_through`, as written.
    pub join_through: Option<String>,
    /// The declaration, on one line.
    pub text: String,
    pub line: usize,
}

/// One `schema` or `embedded_schema`.
#[derive(Clone, Debug)]
pub struct Schema {
    pub module: String,
    /// The table; `None` for an embedded schema.
    pub table: Option<String>,
    pub prefix: Option<String>,
    pub columns: Vec<Column>,
    pub associations: Vec<Association>,
    /// Statements in the schema block that aren't Ecto's, as written.
    pub unread: Vec<(usize, String)>,
    pub source: String,
    pub line: usize,
}

/// `alias` directives in scope: a short name to the module it stands for.
pub type Aliases = BTreeMap<String, String>;

/// What a schema block's statement is read in: the module attributes that configure its schema, the aliases in scope
/// and the conditions it is under (`if Mix.env() == :dev`, `within feature :billing`).
pub struct Within<'w> {
    pub defaults: &'w Defaults,
    pub aliases: &'w Aliases,
    pub conditions: &'w [String],
}

impl<'w> Within<'w> {
    /// The same, under `conditions` instead.
    pub fn with<'c>(&self, conditions: &'c [String]) -> Within<'c>
    where
        'w: 'c,
    {
        Within {
            defaults: self.defaults,
            aliases: self.aliases,
            conditions,
        }
    }
}

/// One use of a macro in a schema block: the statement, the macro's name, its arguments and its `do` block.
pub struct Invocation<'s> {
    pub statement: &'s Expr,
    pub name: &'s str,
    pub args: &'s [Arg],
    pub block: Option<&'s Block>,
}

fn positional(args: &[Arg]) -> Vec<&Expr> {
    args.iter()
        .filter_map(|arg| match arg {
            Arg::Positional(expr) => Some(expr),
            Arg::Pair(..) => None,
        })
        .collect()
}

/// The keyword options of a call: its trailing pairs, or a list literal given positionally at `at`.
fn options(args: &[Arg], at: usize) -> Vec<(&str, &Expr)> {
    let mut pairs: Vec<(&str, &Expr)> = args
        .iter()
        .filter_map(|arg| match arg {
            Arg::Pair(key, value) => Some((key.as_str(), value)),
            Arg::Positional(_) => None,
        })
        .collect();
    if let Some(list) = positional(args).get(at).and_then(|expr| expr.list()) {
        pairs.extend(list.iter().filter_map(|item| match item {
            Arg::Pair(key, value) => Some((key.as_str(), value)),
            Arg::Positional(_) => None,
        }));
    }
    pairs
}

fn option<'a>(pairs: &[(&str, &'a Expr)], key: &str) -> Option<&'a Expr> {
    pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// A name given as an atom or a string.
fn name_of(expr: &Expr) -> Option<String> {
    expr.atom().or(expr.string()).map(str::to_owned)
}

/// Reads a file's schema modules with a schema DSL ([`Dsl`]): what a DSL [`Macro`] works with.
pub struct Reader<'a> {
    path: &'a str,
    using: &'a BTreeMap<String, Defaults>,
    schemas: Vec<Schema>,
    dsl: &'a Dsl,
}

impl Reader<'_> {
    fn module(&mut self, module: &str, body: &[Expr], inherited: &Aliases) {
        let mut aliases = inherited.clone();
        let mut defaults = Defaults::default();
        for statement in body {
            if let Kind::Attribute { name, value: Some(value) } = &statement.kind {
                attribute(&mut defaults, name, value);
                continue;
            }
            let Some((name, args, block)) = statement.local_call() else {
                continue;
            };
            match (name, block) {
                ("alias", None) => alias_directive(args, &mut aliases, module),
                ("use", None) => {
                    if let Some(Arg::Positional(used)) = args.first()
                        && let Some(used) = used.alias()
                    {
                        let mut seen = std::collections::BTreeSet::new();
                        self.apply_using(&resolve(used, module, &aliases), &mut defaults, &mut aliases, &mut seen);
                    }
                }
                ("schema", Some(block)) => {
                    if let Some(table) = positional(args).first().and_then(|e| e.string()) {
                        self.schema(module, Some(table.to_owned()), block, &defaults, &aliases, statement.line);
                    }
                }
                ("embedded_schema", Some(block)) => {
                    let mut embedded = defaults.clone();
                    // An embedded schema's key is a binary ID unless `@primary_key` says otherwise.
                    if embedded.primary_key.is_none() {
                        embedded.primary_key = Some(PrimaryKey::Field {
                            name: "id".into(),
                            r#type: ":binary_id".into(),
                            options: vec![("autogenerate".into(), "true".into())],
                        });
                    }
                    self.schema(module, None, block, &embedded, &aliases, statement.line);
                }
                ("defmodule", Some(block)) => {
                    if let Some(Arg::Positional(name)) = args.first()
                        && let Some(name) = name.alias()
                    {
                        let nested = format!("{module}.{name}");
                        // A nested module is aliased by its first segment where it is defined.
                        let head = name.split('.').next().unwrap_or(name);
                        aliases.insert(head.to_owned(), format!("{module}.{head}"));
                        self.module(&nested, &block.body, &aliases);
                    }
                }
                _ => {}
            }
        }
    }

    /// What `use <module>` brings: the attributes its `__using__` sets, its aliases, and those of the modules it uses
    /// in turn.
    fn apply_using(&self, used: &str, defaults: &mut Defaults, aliases: &mut Aliases, seen: &mut std::collections::BTreeSet<String>) {
        let Some(set) = self.using.get(used).cloned() else {
            return;
        };
        if !seen.insert(used.to_owned()) {
            return;
        }
        defaults.primary_key = set.primary_key.or(defaults.primary_key.take());
        defaults.foreign_key_type = set.foreign_key_type.or(defaults.foreign_key_type.take());
        if !set.timestamps.is_empty() {
            defaults.timestamps = set.timestamps;
        }
        defaults.prefix = set.prefix.or(defaults.prefix.take());
        aliases.extend(set.aliases);
        for nested in &set.uses {
            self.apply_using(nested, defaults, aliases, seen);
        }
    }

    fn schema(&mut self, module: &str, table: Option<String>, block: &Block, defaults: &Defaults, aliases: &Aliases, line: usize) {
        let mut schema = Schema {
            module: module.to_owned(),
            table,
            prefix: defaults.prefix.clone(),
            columns: vec![],
            associations: vec![],
            unread: vec![],
            source: self.path.to_owned(),
            line,
        };
        match defaults.primary_key.clone().unwrap_or(PrimaryKey::Field {
            name: "id".into(),
            r#type: ":id".into(),
            options: vec![("autogenerate".into(), "true".into())],
        }) {
            PrimaryKey::None => {}
            PrimaryKey::Field { name, r#type, options } => {
                let source = options
                    .iter()
                    .find(|(k, _)| k == "source")
                    .map(|(_, v)| v.trim_start_matches(':').to_owned());
                schema.columns.push(Column {
                    field: source.as_ref().map(|_| name.clone()),
                    name: source.unwrap_or(name),
                    r#type,
                    primary_key: true,
                    default: None,
                    values: None,
                    association: None,
                    options: options.into_iter().filter(|(k, _)| k != "source").collect(),
                    conditions: vec![],
                    line,
                });
            }
        }
        let within = Within {
            defaults,
            aliases,
            conditions: &[],
        };
        for statement in &block.body {
            self.statement(&mut schema, statement, &within);
        }
        self.schemas.push(schema);
    }
}

/// The schemas the modules in `statements` (one file's) define, with the `__using__` attributes of `using`.
pub fn schemas(statements: &[Expr], path: &str, using: &BTreeMap<String, Defaults>) -> Vec<Schema> {
    schemas_with(statements, path, using, &Dsl::ecto())
}

/// The schemas the modules in `statements` (one file's) define, their blocks read with `dsl`.
pub fn schemas_with(statements: &[Expr], path: &str, using: &BTreeMap<String, Defaults>, dsl: &Dsl) -> Vec<Schema> {
    let mut reader = Reader {
        path,
        using,
        schemas: vec![],
        dsl,
    };
    for statement in statements {
        if let Some(("defmodule", [Arg::Positional(name), ..], Some(block))) = statement.local_call()
            && let Some(name) = name.alias()
        {
            reader.module(name, &block.body, &Aliases::new());
        }
    }
    reader.schemas
}

/// Places `expr`, and everything in it, at `line`.
fn at_line(expr: &mut Expr, line: usize) {
    expr.line = line;
    let args = |args: &mut Vec<Arg>| {
        for arg in args {
            match arg {
                Arg::Positional(value) | Arg::Pair(_, value) => at_line(value, line),
            }
        }
    };
    match &mut expr.kind {
        Kind::Attribute { value: Some(value), .. } => at_line(value, line),
        Kind::List(items) | Kind::Tuple(items) => args(items),
        Kind::Map { r#struct, entries } => {
            if let Some(r#struct) = r#struct {
                at_line(r#struct, line);
            }
            args(entries);
        }
        Kind::Call(call) => {
            if let Some(receiver) = &mut call.receiver {
                at_line(receiver, line);
            }
            args(&mut call.args);
            if let Some(block) = &mut call.block {
                block.body.iter_mut().for_each(|inner| at_line(inner, line));
                for (_, section) in &mut block.sections {
                    section.iter_mut().for_each(|inner| at_line(inner, line));
                }
            }
        }
        Kind::Binary { left, right, .. } => {
            at_line(left, line);
            at_line(right, line);
        }
        Kind::Unary { operand, .. } => at_line(operand, line),
        Kind::Fn(clauses) => clauses.iter_mut().for_each(|inner| at_line(inner, line)),
        _ => {}
    }
}

mod attributes;
mod dsl;
mod fields;
#[cfg(test)]
mod tests;

use attributes::{alias_directive, attribute, resolve};
pub use attributes::{underscore, using_defaults};
pub use dsl::{Dsl, Macro};
