//! Columns: which a field has, its name and its data.

use super::Builder;
use super::table_id;
use super::values::{flag, value};
use crate::fields;
use crate::python::{Call, Expr};
use crate::state::{Field, Model, Origin};
use serde_json::{Value, json};

/// The automatic `id` key of a model that declares none.
pub(super) fn implicit_key() -> Field {
    Field {
        call: Call {
            function: Box::new(Expr::Name("django.db.models.AutoField".into())),
            args: vec![],
            kwargs: vec![("auto_created".into(), Expr::Bool(true)), ("primary_key".into(), Expr::Bool(true))],
            line: 0,
        },
        origin: Origin {
            path: String::new(),
            line: 0,
        },
    }
}

/// A field's column: its `db_column`, or its name (with `_id` for a key).
pub(super) fn column(name: &str, field: &Field, class: Option<&str>) -> String {
    match field.call.kwarg("db_column").and_then(Expr::as_str) {
        Some(column) => column.to_owned(),
        None if class.is_some_and(fields::is_foreign_key) => format!("{name}_id"),
        None => name.to_owned(),
    }
}

/// A field name's column in `model`: the field's column, or the name itself
/// when it already is one (`author_id`) or names no field.
pub(super) fn column_of(builder: &Builder, model: &Model, name: &str) -> String {
    let name = name.trim_start_matches('-');
    match model.field(name) {
        Some(field) => column(name, field, builder.quiet_class(field)),
        None => name.to_owned(),
    }
}

/// The column data of a field.
pub(super) fn column_data(table: &str, name: &str, field: &Field, class: Option<&'static str>, database_type: Option<String>) -> Value {
    let call = &field.call;
    let kwarg = |key: &str| call.kwarg(key).map_or(Value::Null, value);
    let path = field.class();
    let shown = match class {
        Some(class) => fields::internal_type(class).to_owned(),
        None => path.clone(),
    };
    let primary_key = flag(call, "primary_key", false);
    let max_length = call
        .kwarg("max_length")
        .and_then(Expr::as_int)
        .or_else(|| class.and_then(fields::default_max_length));
    let generated = class == Some("GeneratedField");
    let mut data = json!({
        "table": table_id(table),
        "field": name,
        "fieldClass": path,
        "type": shown,
        "databaseType": database_type,
        "nullable": flag(call, "null", false),
        "primaryKey": primary_key,
        "unique": primary_key || flag(call, "unique", class == Some("OneToOneField")),
        "maxLength": max_length,
        "autoCreated": flag(call, "auto_created", false),
        "hasDefault": call.kwarg("default").is_some(),
        "default": kwarg("default"),
        "dbDefault": kwarg("db_default"),
        "precision": kwarg("max_digits"),
        "scale": kwarg("decimal_places"),
        "autoNow": flag(call, "auto_now", false),
        "autoNowAdd": flag(call, "auto_now_add", false),
        "comment": kwarg("db_comment"),
        "collation": kwarg("db_collation"),
        "tablespace": kwarg("db_tablespace"),
        "generated": if generated { kwarg("expression") } else { Value::Null },
        "persisted": if generated { kwarg("db_persist") } else { Value::Null },
    });
    if class.is_none() {
        data["custom"] = json!(true);
    }
    data
}
