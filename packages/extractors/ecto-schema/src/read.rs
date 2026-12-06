//! Ecto schema modules, read as Ecto's `schema` and `embedded_schema` macros
//! define them: the table, its primary key (`@primary_key`, or fields marked
//! `primary_key: true`), each field's column with its type and options,
//! `belongs_to` foreign-key columns (typed by `@foreign_key_type`),
//! `timestamps` (with `@timestamps_opts`), embeds, and the associations that
//! add no column. Nothing is compiled; attributes a `use`d module's
//! `__using__` sets are read from its source.

use projections_extractor_elixir_support::{Arg, Block, Expr, Kind, keyword};
use std::collections::BTreeMap;

/// A schema's primary key as `@primary_key` configures it.
#[derive(Clone, Debug, PartialEq)]
pub enum PrimaryKey {
    /// `@primary_key false`.
    None,
    /// `{name, type, options}`.
    Field { name: String, r#type: String, options: Vec<(String, String)> },
}

/// The module attributes that configure the schemas after them.
#[derive(Clone, Debug, Default)]
pub struct Defaults {
    pub primary_key: Option<PrimaryKey>,
    pub foreign_key_type: Option<String>,
    pub timestamps: Vec<(String, String)>,
    pub prefix: Option<String>,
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
type Aliases = BTreeMap<String, String>;

/// A module's name with aliases expanded: `Order` to `Shop.Orders.Order`, `__MODULE__` to the module itself.
fn resolve(name: &str, module: &str, aliases: &Aliases) -> String {
    let (head, rest) = name.split_once('.').map_or((name, None), |(h, r)| (h, Some(r)));
    let expanded = if head == "__MODULE__" {
        module.to_owned()
    } else {
        aliases.get(head).cloned().unwrap_or_else(|| head.to_owned())
    };
    match rest {
        Some(rest) => format!("{expanded}.{rest}"),
        None => expanded,
    }
}

/// The aliases an `alias` directive adds: `alias A.B`, `alias A.B, as: C`, `alias A.{B, C}`.
fn alias_directive(args: &[Arg], aliases: &mut Aliases, module: &str) {
    let Some(Arg::Positional(target)) = args.first() else {
        return;
    };
    if let Some(name) = target.alias() {
        let full = resolve(name, module, aliases);
        let short = keyword(&args[1..], "as")
            .and_then(Expr::alias)
            .map(str::to_owned)
            .unwrap_or_else(|| full.rsplit('.').next().unwrap_or(&full).to_owned());
        aliases.insert(short, full);
    } else if let Some((prefix, names)) = target.text.split_once(".{") {
        let prefix = resolve(prefix.trim(), module, aliases);
        for name in names.trim_end_matches('}').split(',') {
            let name: String = name.chars().filter(|c| !c.is_whitespace()).collect();
            if !name.is_empty() {
                let short = name.rsplit('.').next().unwrap_or(&name).to_owned();
                aliases.insert(short, format!("{prefix}.{name}"));
            }
        }
    }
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
fn options<'a>(args: &'a [Arg], at: usize) -> Vec<(&'a str, &'a Expr)> {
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

/// `Shop.Accounts.Customer` to `customer`, as `Ecto.Association.association_key` prefixes keys.
pub fn underscore(module: &str) -> String {
    let last = module.rsplit('.').next().unwrap_or(module);
    let chars: Vec<char> = last.chars().collect();
    let mut out = String::new();
    for (index, c) in chars.iter().enumerate() {
        if c.is_uppercase() {
            let previous = index.checked_sub(1).map(|i| chars[i]);
            let next = chars.get(index + 1);
            if previous.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit())
                || (previous.is_some_and(char::is_uppercase) && next.is_some_and(|n| n.is_lowercase()))
            {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(*c);
        }
    }
    out
}

/// The attributes that configure schemas, set by `@name value`.
fn attribute(defaults: &mut Defaults, name: &str, value: &Expr) {
    match name {
        "primary_key" => {
            defaults.primary_key = Some(match &value.kind {
                Kind::Bool(false) => PrimaryKey::None,
                Kind::Tuple(items) => {
                    let items_positional = positional(items);
                    let name = items_positional.first().and_then(|e| e.atom()).unwrap_or("id").to_owned();
                    let r#type = items_positional.get(1).map_or_else(|| ":id".to_owned(), |e| e.compact());
                    let options = options(items, 2)
                        .iter()
                        .map(|(k, v)| ((*k).to_owned(), v.compact()))
                        .collect();
                    PrimaryKey::Field { name, r#type, options }
                }
                _ => return,
            })
        }
        "foreign_key_type" => defaults.foreign_key_type = Some(value.compact()),
        "timestamps_opts" => {
            if let Some(items) = value.list() {
                defaults.timestamps = options(items, usize::MAX)
                    .iter()
                    .map(|(k, v)| ((*k).to_owned(), v.compact()))
                    .collect();
            }
        }
        "schema_prefix" => defaults.prefix = value.string().map(str::to_owned),
        _ => {}
    }
}

/// The configuring attributes a module's `__using__` macro sets in the modules that use it, by module.
pub fn using_defaults(statements: &[Expr], parent: Option<&str>, found: &mut BTreeMap<String, Defaults>) {
    for statement in statements {
        let Some(("defmodule", [Arg::Positional(name), ..], Some(block))) = statement.local_call() else {
            continue;
        };
        let Some(name) = name.alias() else { continue };
        let module = match parent {
            Some(parent) => format!("{parent}.{name}"),
            None => name.to_owned(),
        };
        for item in &block.body {
            if let Some(("defmacro", [Arg::Positional(head), ..], Some(body))) = item.local_call()
                && head.call().is_some_and(|(name, ..)| name == "__using__")
            {
                let mut defaults = Defaults::default();
                quoted_attributes(&body.body, &mut defaults);
                found.insert(module.clone(), defaults);
            }
        }
        using_defaults(&block.body, Some(&module), found);
    }
}

/// Attributes set inside `quote do ... end` blocks, at any depth.
fn quoted_attributes(body: &[Expr], defaults: &mut Defaults) {
    for statement in body {
        if let Kind::Attribute { name, value: Some(value) } = &statement.kind {
            attribute(defaults, name, value);
        } else if let Some((_, _, Some(block))) = statement.call() {
            quoted_attributes(&block.body, defaults);
        }
    }
}

struct Reader<'a> {
    path: &'a str,
    using: &'a BTreeMap<String, Defaults>,
    schemas: Vec<Schema>,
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
            let Some((name, args, block)) = statement.local_call() else { continue };
            match (name, block) {
                ("alias", None) => alias_directive(args, &mut aliases, module),
                ("use", None) => {
                    if let Some(Arg::Positional(used)) = args.first()
                        && let Some(used) = used.alias()
                        && let Some(set) = self.using.get(&resolve(used, module, &aliases))
                    {
                        let set = set.clone();
                        defaults.primary_key = set.primary_key.or(defaults.primary_key.take());
                        defaults.foreign_key_type = set.foreign_key_type.or(defaults.foreign_key_type.take());
                        if !set.timestamps.is_empty() {
                            defaults.timestamps = set.timestamps;
                        }
                        defaults.prefix = set.prefix.or(defaults.prefix.take());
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

    fn schema(
        &mut self,
        module: &str,
        table: Option<String>,
        block: &Block,
        defaults: &Defaults,
        aliases: &Aliases,
        line: usize,
    ) {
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
                let source = options.iter().find(|(k, _)| k == "source").map(|(_, v)| v.trim_start_matches(':').to_owned());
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
        for statement in &block.body {
            self.field(&mut schema, statement, defaults, aliases, &[]);
        }
        self.schemas.push(schema);
    }

    fn field(&mut self, schema: &mut Schema, statement: &Expr, defaults: &Defaults, aliases: &Aliases, conditions: &[String]) {
        let unread = |schema: &mut Schema| schema.unread.push((statement.line, statement.compact()));
        if matches!(statement.kind, Kind::Attribute { .. }) {
            return;
        }
        let Some((macro_name, args, block)) = statement.local_call() else {
            return unread(schema);
        };
        let positional = positional(args);
        let module = schema.module.clone();
        match macro_name {
            "field" => {
                let Some(name) = positional.first().and_then(|e| e.atom()) else {
                    return unread(schema);
                };
                let r#type = positional.get(1).map_or_else(|| ":string".to_owned(), |e| e.compact());
                let pairs = options(args, 2);
                if option(&pairs, "virtual").and_then(Expr::bool) == Some(true) {
                    return;
                }
                let source = option(&pairs, "source").and_then(name_of);
                schema.columns.push(Column {
                    field: source.as_ref().map(|_| name.to_owned()),
                    name: source.unwrap_or_else(|| name.to_owned()),
                    r#type,
                    primary_key: option(&pairs, "primary_key").and_then(Expr::bool) == Some(true),
                    default: option(&pairs, "default").map(Expr::compact),
                    values: option(&pairs, "values").map(Expr::compact),
                    association: None,
                    options: rest(&pairs, &["source", "primary_key", "default", "values"]),
                    conditions: conditions.to_vec(),
                    line: statement.line,
                });
            }
            "timestamps" => {
                let mut pairs: Vec<(String, String)> = defaults.timestamps.clone();
                for (key, value) in options(args, 0) {
                    pairs.retain(|(k, _)| k != key);
                    pairs.push((key.to_owned(), value.compact()));
                }
                let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
                let r#type = get("type").unwrap_or_else(|| ":naive_datetime".to_owned());
                for stamp in ["inserted_at", "updated_at"] {
                    let name = match get(stamp) {
                        Some(value) if value == "false" => continue,
                        Some(value) => value.trim_start_matches(':').trim_matches('"').to_owned(),
                        None => stamp.to_owned(),
                    };
                    let source = get(&format!("{stamp}_source")).map(|s| s.trim_start_matches(':').trim_matches('"').to_owned());
                    schema.columns.push(Column {
                        field: source.as_ref().map(|_| name.clone()),
                        name: source.unwrap_or(name),
                        r#type: r#type.clone(),
                        primary_key: false,
                        default: None,
                        values: None,
                        association: Some("timestamps".into()),
                        options: vec![],
                        conditions: conditions.to_vec(),
                        line: statement.line,
                    });
                }
            }
            "belongs_to" | "has_one" | "has_many" | "many_to_many" | "embeds_one" | "embeds_many" => {
                let Some(name) = positional.first().and_then(|e| e.atom()) else {
                    return unread(schema);
                };
                let pairs = options(args, 2);
                let target = positional
                    .get(1)
                    .and_then(|e| e.alias())
                    .map(|target| resolve(target, &module, aliases));
                let kind = match macro_name {
                    "belongs_to" => AssociationKind::BelongsTo,
                    "has_one" => AssociationKind::HasOne,
                    "has_many" => AssociationKind::HasMany,
                    "many_to_many" => AssociationKind::ManyToMany,
                    "embeds_one" => AssociationKind::EmbedsOne,
                    _ => AssociationKind::EmbedsMany,
                };
                let foreign_key = option(&pairs, "foreign_key").and_then(name_of);
                let mut association = Association {
                    kind: kind.clone(),
                    name: name.to_owned(),
                    target: target.clone(),
                    foreign_key: foreign_key.clone(),
                    references: option(&pairs, "references").and_then(name_of),
                    join_through: option(&pairs, "join_through").map(|e| match e.alias() {
                        Some(alias) => resolve(alias, &module, aliases),
                        None => e.compact(),
                    }),
                    text: statement.text.lines().next().unwrap_or_default().trim().trim_end_matches(" do").to_owned(),
                    line: statement.line,
                };
                match kind {
                    AssociationKind::BelongsTo => {
                        let key = foreign_key.unwrap_or_else(|| format!("{name}_id"));
                        association.foreign_key = Some(key.clone());
                        if option(&pairs, "define_field").and_then(Expr::bool) != Some(false) {
                            let source = option(&pairs, "source").and_then(name_of);
                            schema.columns.push(Column {
                                field: source.as_ref().map(|_| key.clone()),
                                name: source.unwrap_or(key),
                                r#type: option(&pairs, "type").map(Expr::compact).unwrap_or_else(|| {
                                    defaults.foreign_key_type.clone().unwrap_or_else(|| ":id".to_owned())
                                }),
                                primary_key: option(&pairs, "primary_key").and_then(Expr::bool) == Some(true),
                                default: None,
                                values: None,
                                association: Some(name.to_owned()),
                                options: vec![],
                                conditions: conditions.to_vec(),
                                line: statement.line,
                            });
                        }
                    }
                    AssociationKind::EmbedsOne | AssociationKind::EmbedsMany => {
                        // An embed's own block defines its module, nested in this one.
                        let target = match (block, positional.get(1).and_then(|e| e.alias())) {
                            (Some(block), Some(inline)) => {
                                let nested = format!("{module}.{inline}");
                                let mut embedded = Defaults::default();
                                embedded.primary_key = Some(if option(&pairs, "primary_key").and_then(Expr::bool) == Some(false) {
                                    PrimaryKey::None
                                } else {
                                    PrimaryKey::Field {
                                        name: "id".into(),
                                        r#type: ":binary_id".into(),
                                        options: vec![("autogenerate".into(), "true".into())],
                                    }
                                });
                                self.schema(&nested, None, block, &embedded, aliases, statement.line);
                                Some(nested)
                            }
                            _ => target,
                        };
                        association.target = target.clone();
                        let source = option(&pairs, "source").and_then(name_of);
                        schema.columns.push(Column {
                            field: source.as_ref().map(|_| name.to_owned()),
                            name: source.unwrap_or_else(|| name.to_owned()),
                            r#type: format!("{macro_name} {}", target.unwrap_or_else(|| "?".into())),
                            primary_key: false,
                            default: None,
                            values: None,
                            association: Some(name.to_owned()),
                            options: vec![],
                            conditions: conditions.to_vec(),
                            line: statement.line,
                        });
                    }
                    _ => {}
                }
                schema.associations.push(association);
            }
            // A condition's or another macro's block (`if`, a feature flag): its fields are read with it as their
            // condition, since whether the schema has them depends on it.
            _ if block.is_some() => {
                let block = block.unwrap();
                let head = match (macro_name, args) {
                    ("if" | "unless", [Arg::Positional(test)]) => format!("{macro_name} {}", test.compact()),
                    _ => {
                        let head = statement.text.lines().next().unwrap_or_default().trim();
                        format!("within {}", head.strip_suffix(" do").unwrap_or(head))
                    }
                };
                let mut inner = conditions.to_vec();
                inner.push(head.clone());
                for statement in &block.body {
                    self.field(schema, statement, defaults, aliases, &inner);
                }
                for (section, body) in &block.sections {
                    let mut inner = conditions.to_vec();
                    inner.push(match (section.as_str(), macro_name, args) {
                        ("else", "if", [Arg::Positional(test)]) => format!("unless {}", test.compact()),
                        ("else", "unless", [Arg::Positional(test)]) => format!("if {}", test.compact()),
                        _ => format!("{head} {section}"),
                    });
                    for statement in body {
                        self.field(schema, statement, defaults, aliases, &inner);
                    }
                }
            }
            _ => unread(schema),
        }
    }
}

/// Options other than `skip`, as written.
fn rest(pairs: &[(&str, &Expr)], skip: &[&str]) -> Vec<(String, String)> {
    pairs
        .iter()
        .filter(|(k, _)| !skip.contains(k))
        .map(|(k, v)| ((*k).to_owned(), v.compact()))
        .collect()
}

/// The schemas the modules in `statements` (one file's) define, with the `__using__` attributes of `using`.
pub fn schemas(statements: &[Expr], path: &str, using: &BTreeMap<String, Defaults>) -> Vec<Schema> {
    let mut reader = Reader {
        path,
        using,
        schemas: vec![],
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

#[cfg(test)]
mod tests {
    use super::*;
    use projections_extractor_elixir_support::parse;

    #[test]
    fn resolves_aliases_and_nested_modules() {
        let source = r#"
defmodule Shop.Catalog.Product do
  use Ecto.Schema
  alias Shop.Catalog.{Category, Variant}
  alias Shop.Accounts.Customer, as: Owner

  defmodule Price do
    use Ecto.Schema
    embedded_schema do
      field :amount, :decimal
    end
  end

  schema "products" do
    belongs_to :category, Category
    belongs_to :owner, Owner, foreign_key: :owner_uuid, type: :binary_id
    has_many :variants, Variant
    embeds_one :price, Price
    many_to_many :tags, Shop.Catalog.Tag, join_through: "products_tags"
    field :title, :string, source: :name
    field :score, :float, virtual: true
  end
end
"#;
        let schemas = schemas(&parse(source, "product.ex").unwrap(), "product.ex", &BTreeMap::new());
        assert_eq!(schemas.len(), 2);
        assert_eq!(schemas[0].module, "Shop.Catalog.Product.Price");
        assert_eq!(schemas[0].columns[0].r#type, ":binary_id");
        let product = &schemas[1];
        let targets: Vec<&str> = product.associations.iter().map(|a| a.target.as_deref().unwrap()).collect();
        assert_eq!(
            targets,
            [
                "Shop.Catalog.Category",
                "Shop.Accounts.Customer",
                "Shop.Catalog.Variant",
                "Shop.Catalog.Product.Price",
                "Shop.Catalog.Tag"
            ]
        );
        let columns: Vec<(&str, &str)> = product.columns.iter().map(|c| (c.name.as_str(), c.r#type.as_str())).collect();
        assert_eq!(
            columns,
            [
                ("id", ":id"),
                ("category_id", ":id"),
                ("owner_uuid", ":binary_id"),
                ("price", "embeds_one Shop.Catalog.Product.Price"),
                ("name", ":string"),
            ]
        );
        assert_eq!(product.columns[4].field.as_deref(), Some("title"));
        assert_eq!(underscore("Shop.HTTPClient"), "http_client");
    }
}
