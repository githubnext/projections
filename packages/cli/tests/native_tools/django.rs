//! Django's model registry.

use std::fs;

use serde_json::{Value, json};

use crate::common::{Scratch, canonical, collect, compare, copy, definition, fixtures, items, modified_entities, selected, tool};

#[test]
fn native_django_registry_includes_implicit_objects_stable_moves_and_meaningful_changes() {
    if !selected(&["PROJECTIONS_NATIVE_TESTS"]) && std::env::var("PROJECTIONS_DJANGO_PYTHON").is_err() {
        return;
    }
    let python = tool("PROJECTIONS_DJANGO_PYTHON", "python3");
    let scratch = Scratch::new();
    let root = &scratch.0;
    copy(&fixtures("django-schema").join("django"), root, &["__pycache__"]);
    let input = json!({"settings":"settings","python":python});
    let collect = |inputs: &Value| collect(root, &definition("django-schema", inputs.clone(), json!({})), true);
    let models = root.join("schemaapp/models.py");
    let declared = fs::read_to_string(&models).unwrap();
    fs::write(
        &models,
        format!(
            "import datetime\n{declared}\n\nclass Event(models.Model):\n    day = models.DateField(default=datetime.date.today)\n\n    class Meta:\n        db_table = \"events\"\n"
        ),
    )
    .unwrap();
    let before = collect(&input).unwrap();
    let node = |state: &Value, predicate: &dyn Fn(&Value) -> bool| items(state, "entities").iter().any(predicate);
    assert!(node(&before, &|n| n["label"] == "posts_tags" && n["data"]["autoCreated"] == true));
    assert!(node(&before, &|n| n["label"] == "posts_author_title" && n["data"]["type"] == "unique"));
    assert!(node(&before, &|n| n["label"] == "posts_positive_rating" && n["data"]["type"] == "check"));
    assert!(node(&before, &|n| n["kind"] == "column"
        && n["label"] == "id"
        && n["data"]["autoCreated"] == true));
    assert_eq!(
        items(&before, "entities")
            .iter()
            .find(|n| n["kind"] == "column" && n["label"] == "title")
            .unwrap()["data"]["default"],
        json!({"callable":"schemaapp.defaults.default_title"})
    );
    // A built-in class's method is named by its import path too.
    assert_eq!(
        items(&before, "entities")
            .iter()
            .find(|n| n["kind"] == "column" && n["label"] == "day")
            .unwrap()["data"]["default"],
        json!({"callable":"datetime.date.today"})
    );
    let entities = root.join("schemaapp/entities.py");
    fs::rename(&models, &entities).unwrap();
    fs::write(&models, "from .entities import *\n").unwrap();
    let source = fs::read_to_string(&entities).unwrap();
    fs::write(&entities, format!("# Moved model declarations\n\n{source}")).unwrap();
    assert_eq!(canonical(&before), canonical(&collect(&input).unwrap()));
    let source = fs::read_to_string(&entities).unwrap();
    fs::write(
        &entities,
        source.replace("email =", "contact =").replace("\"email\"]", "\"contact\"]"),
    )
    .unwrap();
    assert_eq!(canonical(&before), canonical(&collect(&input).unwrap()));
    fs::write(&entities, source.replace("max_length=160", "max_length=240")).unwrap();
    let after = collect(&input).unwrap();
    let changed = compare(&before, &after);
    assert!(modified_entities(&changed, &after).iter().any(|n| n["label"] == "email_address"));
    fs::write(
        &entities,
        format!("{source}\nfrom django.db import connection\nconnection.cursor()\n"),
    )
    .unwrap();
    let error = collect(&input).unwrap_err();
    assert!(format!("{error:#}").contains("forbids database access"), "{error:#}");
    let mut wrong = input.clone();
    wrong["settings"] = json!("not_real_settings");
    // A settings module the revision has no file for: the schema is absent, and Python never runs.
    let absent = collect(&wrong).unwrap();
    assert_eq!(absent["presence"], "absent");
    assert_eq!(absent["entities"], json!([]));
    assert_eq!(
        absent["missingInputs"],
        json!(["**/not_real_settings.py", "**/not_real_settings/__init__.py"])
    );
}

/// The extraction of the fixture with `model` appended to its models, run twice to
/// show the same code is recorded identically, or `None` when the suite is not selected.
fn extract_with(model: &str) -> Option<Value> {
    if !selected(&["PROJECTIONS_NATIVE_TESTS"]) && std::env::var("PROJECTIONS_DJANGO_PYTHON").is_err() {
        return None;
    }
    let python = tool("PROJECTIONS_DJANGO_PYTHON", "python3");
    let scratch = Scratch::new();
    let root = &scratch.0;
    copy(&fixtures("django-schema").join("django"), root, &["__pycache__"]);
    let models = root.join("schemaapp/models.py");
    let declared = fs::read_to_string(&models).unwrap();
    fs::write(
        &models,
        format!("from django.utils.translation import gettext_lazy\n{declared}\n\n{model}"),
    )
    .unwrap();
    let definition = definition("django-schema", json!({"settings":"settings","python":python}), json!({}));
    let state = collect(root, &definition, true).unwrap();
    let again = collect(root, &definition, true).unwrap();
    assert_eq!(canonical(&state), canonical(&again));
    assert_eq!(state["metadata"]["limitations"], again["metadata"]["limitations"]);
    Some(state)
}

fn entity<'a>(state: &'a Value, label: &str) -> &'a Value {
    items(state, "entities")
        .iter()
        .find(|n| n["label"] == label)
        .unwrap_or_else(|| panic!("no {label} in {state}"))
}

#[test]
fn native_django_records_a_lazy_constraint_message_as_its_text() {
    let Some(state) = extract_with(
        r#"class Ticket(models.Model):
    number = models.IntegerField()

    class Meta:
        db_table = "tickets"
        constraints = [
            models.CheckConstraint(
                check=Q(number__gte=0),
                name="tickets_positive_number",
                violation_error_message=gettext_lazy("Ticket numbers are never negative"),
            ),
        ]
"#,
    ) else {
        return;
    };
    assert_eq!(
        entity(&state, "tickets_positive_number")["data"]["definition"]["options"]["violation_error_message"],
        "Ticket numbers are never negative"
    );
}

#[test]
fn native_django_names_a_callable_instance_default_by_its_class() {
    let Some(state) = extract_with(
        r#"class NextNumber:
    def __call__(self):
        raise AssertionError("Collectors must never evaluate defaults")


class Ticket(models.Model):
    number = models.IntegerField(default=NextNumber())

    class Meta:
        db_table = "tickets"
"#,
    ) else {
        return;
    };
    assert_eq!(
        entity(&state, "number")["data"]["default"],
        json!({"callableInstance":"schemaapp.models.NextNumber"})
    );
}

#[test]
fn native_django_names_a_lambda_default_by_its_qualified_name() {
    let Some(state) = extract_with(
        r#"class Ticket(models.Model):
    prefix = models.CharField(max_length=8, default=lambda: "T")

    class Meta:
        db_table = "tickets"
"#,
    ) else {
        return;
    };
    assert_eq!(
        entity(&state, "prefix")["data"]["default"],
        json!({"callable":"schemaapp.models.Ticket.<lambda>"})
    );
}

/// A value with no stable form is recorded as null with a limitation naming where it
/// is, and the rest of the schema is still extracted.
#[test]
fn native_django_records_an_opaque_value_as_a_limitation_without_failing() {
    let Some(state) = extract_with(
        r#"import uuid

from django.utils.functional import lazy


class Failing:
    def deconstruct(self):
        raise ValueError("Failing at " + hex(id(self)))


class Ticket(models.Model):
    opaque = models.CharField(max_length=8, default=object())
    token = models.CharField(max_length=32, default=lazy(lambda: uuid.uuid4().hex, str)())
    failing = models.CharField(max_length=8, default=Failing())

    class Meta:
        db_table = "tickets"
        constraints = [
            models.CheckConstraint(check=Q(opaque=""), name="tickets_opaque_message", violation_error_message=object()),
        ]
"#,
    ) else {
        return;
    };
    assert_eq!(entity(&state, "opaque")["data"]["default"], Value::Null);
    assert_eq!(entity(&state, "opaque")["data"]["hasDefault"], true);
    assert_eq!(entity(&state, "token")["data"]["default"], Value::Null);
    assert_eq!(entity(&state, "failing")["data"]["default"], Value::Null);
    assert_eq!(entity(&state, "tickets_opaque_message")["data"]["definition"], Value::Null);
    assert!(entity(&state, "posts_positive_rating")["data"]["definition"].is_object());
    let limitations = state["metadata"]["limitations"].as_array().unwrap();
    for expected in [
        "schemaapp.Ticket.opaque default was recorded as null: Unsupported stable schema metadata type: builtins.object",
        "schemaapp.Ticket.tickets_opaque_message definition was recorded as null: Unsupported stable schema metadata type: builtins.object",
        // A lazy value that isn't a translation is never evaluated, so it can't differ between runs.
        "schemaapp.Ticket.token default was recorded as null: Lazy value of schemaapp.models.Ticket.<lambda> is not a translation and is never evaluated",
        // An error raised by project code is named by its type, never by a message that may hold a memory address.
        "schemaapp.Ticket.failing default was recorded as null: serializing it raised builtins.ValueError",
    ] {
        assert!(limitations.iter().any(|item| item == expected), "{expected} not in {limitations:?}");
    }
}

#[test]
fn native_django_imports_a_project_in_a_subdirectory_and_keeps_the_apps_named() {
    if !selected(&["PROJECTIONS_NATIVE_TESTS"]) && std::env::var("PROJECTIONS_DJANGO_PYTHON").is_err() {
        return;
    }
    let python = tool("PROJECTIONS_DJANGO_PYTHON", "python3");
    let scratch = Scratch::new();
    let root = &scratch.0;
    // The Django project is in `site/`, which its own modules are imported from.
    let site = root.join("site");
    copy(&fixtures("django-schema").join("django"), &site, &["__pycache__"]);
    fs::create_dir_all(site.join("extras")).unwrap();
    fs::write(site.join("extras/__init__.py"), "").unwrap();
    fs::write(
        site.join("extras/models.py"),
        "from django.db import models\n\n\nclass Badge(models.Model):\n    author = models.ForeignKey(\"schemaapp.Author\", on_delete=models.CASCADE)\n",
    )
    .unwrap();
    let settings = fs::read_to_string(site.join("settings.py")).unwrap();
    fs::write(
        site.join("settings.py"),
        settings.replace("INSTALLED_APPS = [\"schemaapp\"]", "INSTALLED_APPS = [\"schemaapp\", \"extras\"]"),
    )
    .unwrap();
    let inputs = |apps: Value| json!({"settings": "settings", "root": "site", "apps": apps, "python": python});
    let state = collect(root, &definition("django-schema", inputs(json!(["extras"])), json!({})), true).unwrap();
    let tables: Vec<&str> = items(&state, "entities")
        .iter()
        .filter(|n| n["kind"] == "table")
        .map(|n| n["label"].as_str().unwrap())
        .collect();
    assert_eq!(tables, ["extras_badge"]);
    // The key to the other app's table names it, but links to nothing.
    let key = items(&state, "entities")
        .iter()
        .find(|n| n["data"]["type"] == "foreign-key")
        .unwrap();
    assert_eq!(key["data"]["target"], "table:authors");
    assert!(!items(&state, "relationships").iter().any(|r| r["kind"] == "references"));
    assert!(
        state["metadata"]["limitations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l.as_str().unwrap().starts_with("Only the apps inputs.apps names (extras)"))
    );
    let error = collect(root, &definition("django-schema", inputs(json!(["shop"])), json!({})), true).unwrap_err();
    assert!(
        format!("{error:#}").contains("inputs.apps names shop, which no installed app is labelled"),
        "{error:#}"
    );
}
