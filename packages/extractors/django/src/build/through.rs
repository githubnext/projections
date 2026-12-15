//! The table Django creates for a many-to-many field without a `through` model.

use super::columns::column_data;
use super::keys::Target;
use super::values::{flag, value};
use super::{Builder, column_id, table_id};
use crate::fields;
use crate::python::{Call, Expr, render};
use crate::state::{Field, Model, Opaque};
use anyhow::Result;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The table Django creates for a many-to-many field without a `through`
/// model: `<table>_<field>`, keys to both models, unique together.
pub(super) fn through(
    builder: &mut Builder,
    model: &Model,
    name: &str,
    field: &Field,
    columns: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<()> {
    let call = &field.call;
    if call.kwarg("through").is_some_and(|t| !t.is_none()) {
        return Ok(());
    }
    let table = model.table();
    let through = call
        .kwarg("db_table")
        .and_then(Expr::as_str)
        .map_or_else(|| format!("{table}_{name}"), str::to_owned);
    let Some(target) = builder.target(model, field, 0) else {
        builder.opaque.push(Opaque {
            kind: "relation".into(),
            detail: format!(
                "{}.{}.{name}: {}",
                model.app,
                model.name,
                call.arg(0, "to").map(render).unwrap_or_default()
            ),
            origin: field.origin.clone(),
        });
        return Ok(());
    };
    let source = model.name.to_lowercase();
    let target_name = target.label.rsplit('.').next().unwrap_or_default().to_lowercase();
    // Django tells the two keys apart by model name alone: `sales.Product` to `inventory.Product` is from_ and to_ too.
    let (from, to) = if target_name == source {
        (format!("from_{source}_id"), format!("to_{source}_id"))
    } else {
        (format!("{source}_id"), format!("{target_name}_id"))
    };
    let (_, key_class, key_call) = builder.primary_key(model);
    let source_type = match key_class {
        Some(class) if fields::is_foreign_key(class) => {
            let key = model.fields.iter().find(|(_, f)| flag(&f.call, "primary_key", false));
            key.and_then(|(_, f)| builder.target(model, f, 0)).and_then(|t| t.database_type)
        }
        Some(class) => fields::related_type(class, &key_call, builder.settings.backend),
        None => None,
    };
    // Its key is automatic, of the source model's automatic key class.
    let id_class = key_class
        .filter(|class| matches!(*class, "AutoField" | "BigAutoField" | "SmallAutoField"))
        .unwrap_or("AutoField");
    let origin = &field.origin;
    let data = json!({
        "app": model.app,
        "model": format!("{}.{}_{name}", model.app, model.name),
        "managed": model.managed,
        "autoCreated": true,
        "comment": null,
        "tablespace": call.kwarg("db_tablespace").map_or(Value::Null, value),
    });
    builder.entity("table", table_id(&through), &through, data, origin)?;
    let key = Field {
        call: Call {
            function: Box::new(Expr::Name(format!("django.db.models.{id_class}"))),
            args: vec![],
            kwargs: vec![("auto_created".into(), Expr::Bool(true)), ("primary_key".into(), Expr::Bool(true))],
            line: origin.line,
        },
        origin: origin.clone(),
    };
    let key_type = fields::database_type(id_class, &key.call, builder.settings.backend);
    let mut known = BTreeSet::new();
    let foreign = |label: &str| Field {
        call: Call {
            function: Box::new(Expr::Name("django.db.models.ForeignKey".into())),
            args: vec![],
            kwargs: vec![
                ("to".into(), Expr::Str(label.to_owned())),
                ("on_delete".into(), Expr::Name("django.db.models.deletion.CASCADE".into())),
            ],
            line: origin.line,
        },
        origin: origin.clone(),
    };
    let source_label = format!("{}.{}", model.app, model.name);
    for (column, class, field, database_type) in [
        ("id".to_owned(), "BigAutoField", key, key_type),
        (from.clone(), "ForeignKey", foreign(&source_label), source_type),
        (to.clone(), "ForeignKey", foreign(&target.label), target.database_type.clone()),
    ] {
        let class = if column == "id" { id_class } else { class };
        let field_name = column.trim_end_matches("_id").to_owned();
        let data = column_data(
            &through,
            if column == "id" { "id" } else { &field_name },
            &field,
            Some(class),
            database_type,
        );
        let identity = column_id(&through, &column);
        builder.entity("column", identity.clone(), &column, data, origin)?;
        builder.relationship("contains", &table_id(&through), &identity, "", origin);
        known.insert(column);
    }
    columns.insert(through.clone(), known.clone());
    builder.constraint(&through, "primary-key", &["id".into()], None, Map::new(), origin, &known)?;
    builder.constraint(&through, "unique", &[from.clone(), to.clone()], None, Map::new(), origin, &known)?;
    let enforced = flag(call, "db_constraint", true);
    let cascade = json!({"callable": "django.db.models.deletion.CASCADE"});
    let source_target = Target {
        label: source_label.to_lowercase(),
        table: Some(table.clone()),
        column: builder.primary_key(model).0,
        database_type: None,
        read: true,
        swappable: None,
    };
    for (column, target) in [(&from, &source_target), (&to, &target)] {
        builder.constraint(&through, "index", std::slice::from_ref(column), None, Map::new(), origin, &known)?;
        builder.foreign_key(&through, column, target, enforced, cascade.clone(), origin, &known)?;
    }
    Ok(())
}
