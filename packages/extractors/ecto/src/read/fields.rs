//! The statements of a schema block: fields, timestamps, associations and embeds, and the blocks they may be in.

use super::{
    Association, AssociationKind, Column, Defaults, Invocation, PrimaryKey, Reader, Schema, Within, at_line, name_of, option, options,
    positional, resolve,
};
use projections_extractor_elixir_support::{Arg, Expr, Kind};

impl Reader<'_> {
    /// Reads one statement of a schema block as the DSL's macro of its name does: one the DSL lacks is another
    /// library's macro or a condition ([`Reader::unknown`]).
    pub fn statement(&mut self, schema: &mut Schema, statement: &Expr, within: &Within) {
        if matches!(statement.kind, Kind::Attribute { .. }) {
            return;
        }
        let Some((name, args, block)) = statement.local_call() else {
            return unread(schema, statement);
        };
        let invocation = Invocation {
            statement,
            name,
            args,
            block,
        };
        match self.dsl.get(name).cloned() {
            Some(read) => (read.read)(self, schema, &invocation, within),
            None => self.unknown(schema, &invocation, within),
        }
    }

    /// A condition's or another macro's block (`if`, a feature flag): its fields are read with it as their condition,
    /// since whether the schema has them depends on it. Without a block, the statement isn't Ecto's: it is listed in
    /// the table's `data.unread`.
    pub fn unknown(&mut self, schema: &mut Schema, invocation: &Invocation, within: &Within) {
        let (statement, macro_name, args) = (invocation.statement, invocation.name, invocation.args);
        let conditions = within.conditions;
        let Some(block) = invocation.block else {
            return unread(schema, statement);
        };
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
            self.statement(schema, statement, &within.with(&inner));
        }
        for (section, body) in &block.sections {
            let mut inner = conditions.to_vec();
            inner.push(match (section.as_str(), macro_name, args) {
                ("else", "if", [Arg::Positional(test)]) => format!("unless {}", test.compact()),
                ("else", "unless", [Arg::Positional(test)]) => format!("if {}", test.compact()),
                _ => format!("{head} {section}"),
            });
            for statement in body {
                self.statement(schema, statement, &within.with(&inner));
            }
        }
    }

    /// Evaluates `elixir`, schema DSL that `statement` stands for, in the schema being read, as if it were written at
    /// `statement`'s line: every expression it holds, however many lines it spans, gives that line as its evidence. How
    /// a house macro says which fields and associations it declares.
    pub fn expand(&mut self, schema: &mut Schema, statement: &Expr, elixir: &str, within: &Within) -> anyhow::Result<()> {
        let mut body = projections_extractor_elixir_support::parse(elixir, self.path)?;
        for expr in &mut body {
            at_line(expr, statement.line);
        }
        for expr in &body {
            self.statement(schema, expr, within);
        }
        Ok(())
    }

    /// `field :name, type, options`: a column.
    pub(super) fn field(&mut self, schema: &mut Schema, call: &Invocation, within: &Within) {
        let (statement, args) = (call.statement, call.args);
        let conditions = within.conditions;
        let positional = positional(args);
        let Some(name) = positional.first().and_then(|e| e.atom()) else {
            return unread(schema, statement);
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

    /// `timestamps(options)`: the inserted and updated columns, as `@timestamps_opts` and its options name and type
    /// them.
    pub(super) fn timestamps(&mut self, schema: &mut Schema, call: &Invocation, within: &Within) {
        let (statement, args, defaults, conditions) = (call.statement, call.args, within.defaults, within.conditions);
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

    /// `belongs_to`, `has_one`, `has_many`, `many_to_many`, `embeds_one` and `embeds_many`: an association, with the
    /// column `belongs_to` or an embed declares. `macro_name` is the Ecto macro's own name, so the macro means the same
    /// under any name a DSL defines it by.
    pub(super) fn association(&mut self, schema: &mut Schema, call: &Invocation, within: &Within, macro_name: &str) {
        let (statement, args, block) = (call.statement, call.args, call.block);
        let (defaults, aliases, conditions) = (within.defaults, within.aliases, within.conditions);
        let positional = positional(args);
        let module = schema.module.clone();
        let Some(name) = positional.first().and_then(|e| e.atom()) else {
            return unread(schema, statement);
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
            text: statement
                .text
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .trim_end_matches(" do")
                .to_owned(),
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
                        r#type: option(&pairs, "type")
                            .map(Expr::compact)
                            .unwrap_or_else(|| defaults.foreign_key_type.clone().unwrap_or_else(|| ":id".to_owned())),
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
                        let primary_key = if option(&pairs, "primary_key").and_then(Expr::bool) == Some(false) {
                            PrimaryKey::None
                        } else {
                            PrimaryKey::Field {
                                name: "id".into(),
                                r#type: ":binary_id".into(),
                                options: vec![("autogenerate".into(), "true".into())],
                            }
                        };
                        let embedded = Defaults {
                            primary_key: Some(primary_key),
                            ..Defaults::default()
                        };
                        self.schema(&nested, None, block, &embedded, aliases, statement.line);
                        Some(nested)
                    }
                    _ => target,
                };
                association.target = target.clone();
                let written = positional.get(1).map(|e| e.text.as_str());
                let source = option(&pairs, "source").and_then(name_of);
                schema.columns.push(Column {
                    field: source.as_ref().map(|_| name.to_owned()),
                    name: source.unwrap_or_else(|| name.to_owned()),
                    // The type as written (`embeds_one Address`); the module it resolves to is an option.
                    r#type: format!("{macro_name} {}", written.unwrap_or("?")),
                    primary_key: false,
                    default: None,
                    values: None,
                    association: Some(name.to_owned()),
                    options: target.map(|target| vec![("embeds".to_owned(), target)]).unwrap_or_default(),
                    conditions: conditions.to_vec(),
                    line: statement.line,
                });
            }
            _ => {}
        }
        schema.associations.push(association);
    }
}

/// Lists `statement` in the table's `data.unread`: it isn't Ecto's.
fn unread(schema: &mut Schema, statement: &Expr) {
    schema.unread.push((statement.line, statement.compact()));
}

/// Options other than `skip`, as written.
pub(super) fn rest(pairs: &[(&str, &Expr)], skip: &[&str]) -> Vec<(String, String)> {
    pairs
        .iter()
        .filter(|(k, _)| !skip.contains(k))
        .map(|(k, v)| ((*k).to_owned(), v.compact()))
        .collect()
}
