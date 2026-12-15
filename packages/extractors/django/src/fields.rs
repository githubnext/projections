//! Django's field classes: which a migration names, the internal type each
//! has, and the column type Django's schema editor gives it on each backend.

use crate::migrations::path;
use crate::python::{Call, Expr};
use anyhow::{Result, bail};

/// The backends whose column types Projections knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Postgresql,
    Mysql,
    Sqlite,
}

impl Backend {
    pub fn parse(name: &str) -> Result<Self> {
        Ok(match name {
            "postgresql" | "postgres" => Backend::Postgresql,
            "mysql" => Backend::Mysql,
            "sqlite" | "sqlite3" => Backend::Sqlite,
            _ => bail!("inputs.backend must be postgresql, mysql or sqlite, not {name}"),
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Backend::Postgresql => "postgresql",
            Backend::Mysql => "mysql",
            Backend::Sqlite => "sqlite",
        }
    }
}

/// Django's model field classes, from `django.db.models`.
const MODELS: [&str; 35] = [
    "AutoField",
    "BigAutoField",
    "SmallAutoField",
    "BigIntegerField",
    "BinaryField",
    "BooleanField",
    "CharField",
    "CommaSeparatedIntegerField",
    "DateField",
    "DateTimeField",
    "DecimalField",
    "DurationField",
    "EmailField",
    "FileField",
    "FilePathField",
    "FloatField",
    "GeneratedField",
    "GenericIPAddressField",
    "IPAddressField",
    "ImageField",
    "IntegerField",
    "JSONField",
    "NullBooleanField",
    "PositiveBigIntegerField",
    "PositiveIntegerField",
    "PositiveSmallIntegerField",
    "SlugField",
    "SmallIntegerField",
    "TextField",
    "TimeField",
    "URLField",
    "UUIDField",
    "ForeignKey",
    "OneToOneField",
    "ManyToManyField",
];

/// `django.contrib.postgres`'s field classes.
const POSTGRES: [&str; 12] = [
    "ArrayField",
    "HStoreField",
    "CICharField",
    "CIEmailField",
    "CITextField",
    "IntegerRangeField",
    "BigIntegerRangeField",
    "DecimalRangeField",
    "DateTimeRangeField",
    "DateRangeField",
    "JSONField",
    "SearchVectorField",
];

/// `django.contrib.gis`'s field classes.
const GIS: [&str; 9] = [
    "GeometryField",
    "PointField",
    "LineStringField",
    "PolygonField",
    "MultiPointField",
    "MultiLineStringField",
    "MultiPolygonField",
    "GeometryCollectionField",
    "RasterField",
];

/// The Django field class `path` names (`django.db.models.CharField`,
/// `django.contrib.postgres.fields.ArrayField`): its class name, or `None` for
/// a class Django doesn't define.
pub fn django_class(path: &str) -> Option<&'static str> {
    let (module, name) = path.rsplit_once('.').unwrap_or(("", path));
    let known = |list: &[&'static str]| list.iter().copied().find(|class| *class == name);
    if module == "django.db.models" || module.starts_with("django.db.models.fields") {
        return known(&MODELS).or(match name {
            "CompositePrimaryKey" => Some("CompositePrimaryKey"),
            _ => None,
        });
    }
    if module.starts_with("django.contrib.postgres.fields") || module == "django.contrib.postgres.search" {
        return known(&POSTGRES).map(|class| if class == "JSONField" { "JSONField" } else { class });
    }
    if module.starts_with("django.contrib.gis.db.models") {
        return known(&GIS).or_else(|| known(&MODELS));
    }
    None
}

/// Whether `class` is a field class Projections reads, given as a class name or path.
pub fn known(class: &str) -> Option<&'static str> {
    django_class(class).or_else(|| {
        MODELS
            .iter()
            .chain(&POSTGRES)
            .chain(&GIS)
            .chain(&["CompositePrimaryKey"])
            .copied()
            .find(|known| *known == class)
    })
}

/// Whether a field class makes a foreign-key column.
pub fn is_foreign_key(class: &str) -> bool {
    matches!(class, "ForeignKey" | "OneToOneField")
}

/// The internal type Django reports for a field class (`Field.get_internal_type()`).
pub fn internal_type(class: &str) -> &str {
    match class {
        "EmailField" | "URLField" | "CommaSeparatedIntegerField" => "CharField",
        "ImageField" => "FileField",
        "CIEmailField" => "CICharField",
        other => other,
    }
}

/// The `max_length` a field class has when its call gives none.
pub fn default_max_length(class: &str) -> Option<i64> {
    match class {
        "EmailField" | "CIEmailField" => Some(254),
        "URLField" => Some(200),
        "SlugField" => Some(50),
        "FileField" | "ImageField" | "FilePathField" => Some(100),
        "GenericIPAddressField" => Some(39),
        "UUIDField" => Some(32),
        _ => None,
    }
}

fn number(call: &Call, name: &str) -> Option<String> {
    call.kwarg(name).and_then(|value| match value {
        Expr::Number(text) => Some(text.clone()),
        _ => None,
    })
}

/// The column type `class`, called as `call`, has on `backend`, as Django's
/// schema editor writes it; `None` when it depends on more than the
/// migration says. A key's column takes its target's type: `rel` gives it.
pub fn database_type(class: &str, call: &Call, backend: Backend) -> Option<String> {
    let max_length = number(call, "max_length").or_else(|| default_max_length(class).map(|n| n.to_string()));
    let varchar = || match &max_length {
        Some(length) => format!("varchar({length})"),
        None => "varchar".to_owned(),
    };
    let decimal = || match (number(call, "max_digits"), number(call, "decimal_places")) {
        (Some(digits), Some(places)) => format!("numeric({digits}, {places})"),
        _ => "numeric".to_owned(),
    };
    use Backend::*;
    let shown = match (internal_type(class), backend) {
        ("AutoField" | "IntegerField", Postgresql | Sqlite) => "integer".into(),
        ("AutoField", Mysql) => "integer AUTO_INCREMENT".into(),
        ("BigAutoField", Postgresql) | ("BigIntegerField", _) => "bigint".into(),
        ("BigAutoField", Mysql) => "bigint AUTO_INCREMENT".into(),
        ("BigAutoField" | "SmallAutoField", Sqlite) => "integer".into(),
        ("SmallAutoField", Postgresql) | ("SmallIntegerField", _) => "smallint".into(),
        ("SmallAutoField", Mysql) => "smallint AUTO_INCREMENT".into(),
        ("IntegerField", Mysql) => "integer".into(),
        ("BinaryField", Postgresql) => "bytea".into(),
        ("BinaryField", Mysql) => "longblob".into(),
        ("BinaryField", Sqlite) => "BLOB".into(),
        ("BooleanField" | "NullBooleanField", Postgresql) => "boolean".into(),
        ("BooleanField" | "NullBooleanField", _) => "bool".into(),
        ("CharField" | "SlugField" | "FileField" | "FilePathField", _) => varchar(),
        ("DateField", _) => "date".into(),
        ("DateTimeField", Postgresql) => "timestamp with time zone".into(),
        ("DateTimeField", Mysql) => "datetime(6)".into(),
        ("DateTimeField", Sqlite) => "datetime".into(),
        ("DecimalField", Postgresql | Mysql) => decimal(),
        ("DecimalField", Sqlite) => "decimal".into(),
        ("DurationField", Postgresql) => "interval".into(),
        ("DurationField", _) => "bigint".into(),
        ("FloatField", Postgresql | Mysql) => "double precision".into(),
        ("FloatField", Sqlite) => "real".into(),
        ("IPAddressField" | "GenericIPAddressField", Postgresql) => "inet".into(),
        ("IPAddressField", _) => "char(15)".into(),
        ("GenericIPAddressField", _) => "char(39)".into(),
        ("JSONField", Postgresql) => "jsonb".into(),
        ("JSONField", Mysql) => "json".into(),
        ("JSONField", Sqlite) => "text".into(),
        ("PositiveBigIntegerField", Postgresql) => "bigint".into(),
        ("PositiveBigIntegerField", Mysql) => "bigint UNSIGNED".into(),
        ("PositiveBigIntegerField", Sqlite) => "bigint unsigned".into(),
        ("PositiveIntegerField", Postgresql) => "integer".into(),
        ("PositiveIntegerField", Mysql) => "integer UNSIGNED".into(),
        ("PositiveIntegerField", Sqlite) => "integer unsigned".into(),
        ("PositiveSmallIntegerField", Postgresql) => "smallint".into(),
        ("PositiveSmallIntegerField", Mysql) => "smallint UNSIGNED".into(),
        ("PositiveSmallIntegerField", Sqlite) => "smallint unsigned".into(),
        ("TextField", Mysql) => "longtext".into(),
        ("TextField", _) => "text".into(),
        ("TimeField", Mysql) => "time(6)".into(),
        ("TimeField", _) => "time".into(),
        ("UUIDField", Postgresql) => "uuid".into(),
        ("UUIDField", _) => "char(32)".into(),
        ("HStoreField", Postgresql) => "hstore".into(),
        ("CICharField" | "CITextField", Postgresql) => "citext".into(),
        ("IntegerRangeField", Postgresql) => "int4range".into(),
        ("BigIntegerRangeField", Postgresql) => "int8range".into(),
        ("DecimalRangeField", Postgresql) => "numrange".into(),
        ("DateTimeRangeField", Postgresql) => "tstzrange".into(),
        ("DateRangeField", Postgresql) => "daterange".into(),
        ("SearchVectorField", Postgresql) => "tsvector".into(),
        ("ArrayField", Postgresql) => {
            let base = match call.arg(0, "base_field") {
                Some(Expr::Call(base)) => path(&base.function)
                    .and_then(known)
                    .and_then(|class| database_type(class, base, backend))?,
                _ => return None,
            };
            match number(call, "size") {
                Some(size) => format!("{base}[{size}]"),
                None => format!("{base}[]"),
            }
        }
        ("RasterField", Postgresql) => "raster".into(),
        (gis, Postgresql | Mysql) if GIS.contains(&gis) => {
            let geometry = gis.trim_end_matches("Field").to_uppercase();
            if backend == Mysql {
                geometry
            } else {
                let srid = number(call, "srid").unwrap_or_else(|| "4326".into());
                let kind = if call.kwarg("geography").and_then(Expr::as_bool) == Some(true) {
                    "geography"
                } else {
                    "geometry"
                };
                format!("{kind}({geometry},{srid})")
            }
        }
        _ => return None,
    };
    Some(shown)
}

/// The type a key column referencing a field of `class` has
/// (`Field.rel_db_type`): an automatic key's plain integer type, otherwise
/// the field's own.
pub fn related_type(class: &str, call: &Call, backend: Backend) -> Option<String> {
    let plain = match (class, backend) {
        ("AutoField", _) => "IntegerField",
        ("BigAutoField", _) => "BigIntegerField",
        ("SmallAutoField", _) => "SmallIntegerField",
        // Only MySQL's keys match an unsigned type.
        ("PositiveIntegerField", Backend::Postgresql | Backend::Sqlite) => "IntegerField",
        ("PositiveBigIntegerField", Backend::Postgresql | Backend::Sqlite) => "BigIntegerField",
        ("PositiveSmallIntegerField", Backend::Postgresql | Backend::Sqlite) => "SmallIntegerField",
        (other, _) => other,
    };
    database_type(plain, call, backend)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(kwargs: &[(&str, Expr)]) -> Call {
        Call {
            function: Box::new(Expr::Name("f".into())),
            args: vec![],
            kwargs: kwargs.iter().map(|(k, v)| ((*k).into(), v.clone())).collect(),
            line: 1,
        }
    }

    #[test]
    fn column_types_follow_each_backend() {
        let n = |text: &str| Expr::Number(text.into());
        let money = call(&[("max_digits", n("12")), ("decimal_places", n("3"))]);
        assert_eq!(
            database_type("DecimalField", &money, Backend::Postgresql).unwrap(),
            "numeric(12, 3)"
        );
        assert_eq!(database_type("DecimalField", &money, Backend::Sqlite).unwrap(), "decimal");
        assert_eq!(database_type("EmailField", &call(&[]), Backend::Mysql).unwrap(), "varchar(254)");
        assert_eq!(database_type("DateTimeField", &call(&[]), Backend::Mysql).unwrap(), "datetime(6)");
        assert_eq!(database_type("BigAutoField", &call(&[]), Backend::Sqlite).unwrap(), "integer");
        assert_eq!(related_type("BigAutoField", &call(&[]), Backend::Sqlite).unwrap(), "bigint");
        assert_eq!(related_type("AutoField", &call(&[]), Backend::Mysql).unwrap(), "integer");
        let base = Expr::Call(Call {
            function: Box::new(Expr::Name("django.db.models.CharField".into())),
            args: vec![],
            kwargs: vec![("max_length".into(), n("20"))],
            line: 1,
        });
        let array = call(&[("base_field", base), ("size", n("3"))]);
        assert_eq!(database_type("ArrayField", &array, Backend::Postgresql).unwrap(), "varchar(20)[3]");
        assert_eq!(database_type("ArrayField", &array, Backend::Mysql), None);
        let point = call(&[("srid", n("3857"))]);
        assert_eq!(
            database_type("PointField", &point, Backend::Postgresql).unwrap(),
            "geometry(POINT,3857)"
        );
    }

    #[test]
    fn only_django_s_own_classes_are_known() {
        assert_eq!(django_class("django.db.models.CharField"), Some("CharField"));
        assert_eq!(django_class("django.db.models.fields.related.ForeignKey"), Some("ForeignKey"));
        assert_eq!(django_class("django.contrib.postgres.fields.ArrayField"), Some("ArrayField"));
        assert_eq!(django_class("shop.fields.MoneyField"), None);
        assert_eq!(django_class("django.db.models.Index"), None);
        assert_eq!(known("ForeignKey"), Some("ForeignKey"));
        assert_eq!(known("Nope"), None);
    }
}
