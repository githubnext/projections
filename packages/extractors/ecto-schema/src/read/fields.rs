//! The statements of a schema block: fields, timestamps, associations and embeds, and the blocks they may be in.

use super::{
    Aliases, Association, AssociationKind, Column, Defaults, PrimaryKey, Reader, Schema, name_of, option, options, positional, resolve,
};
use projections_extractor_elixir_support::{Arg, Expr, Kind};

impl Reader<'_> {
    pub(super) fn field(&mut self, schema: &mut Schema, statement: &Expr, defaults: &Defaults, aliases: &Aliases, conditions: &[String]) {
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
pub(super) fn rest(pairs: &[(&str, &Expr)], skip: &[&str]) -> Vec<(String, String)> {
    pairs
        .iter()
        .filter(|(k, _)| !skip.contains(k))
        .map(|(k, v)| ((*k).to_owned(), v.compact()))
        .collect()
}
