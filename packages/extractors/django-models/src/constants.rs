//! The library's names and fixed texts.

/// The built-in this library is the core of; the helper reads its facts whatever the ID of the definition that runs it.
pub const EXTRACTOR: &str = "django-schema";

/// The schema it writes.
pub const SCHEMA: &str = "database/v0";

/// The version of the facts the helper writes ([`crate::Facts::version`]).
pub const FACTS_VERSION: &str = "django-models/v0";

/// The helper as a Projections distribution installs it, relative to its helper directory.
pub const INSTALLED_HELPER: &str = "helpers/python/django_schema.py";

/// The helper's directory in a source checkout, relative to this crate.
pub const HELPER_DIRECTORY: &str = "helper";

/// The helper's entry script.
pub const HELPER_FILE: &str = "django_schema.py";

/// What an invalid `inputs.apps` is, in the helper's words.
pub const APPS_PROBLEM: &str = "inputs.apps must be a nonempty list of app labels";

/// The interpreter a definition without `inputs.python` runs.
pub const DEFAULT_PYTHON: &str = "python3";

/// Draws each model's table, its columns and their single-column keys ([`crate::tables`]).
pub const STAGE_TABLES: &str = "django-schema/tables";
/// Draws each model's composite primary key, `unique_together`, `index_together`, indexes and constraints
/// ([`crate::constraints`]).
pub const STAGE_CONSTRAINTS: &str = "django-schema/constraints";
/// Draws each model's foreign keys and ORM-only relations, and what they reference ([`crate::relations`]).
pub const STAGE_RELATIONS: &str = "django-schema/relations";
/// Writes the metadata: the framework, its versions, the settings, the backend and the limitations
/// ([`crate::metadata`]).
pub const STAGE_METADATA: &str = "django-schema/metadata";

/// How sure the built-in is of every item: Django itself resolved it.
pub const AUTHORITATIVE: &str = "authoritative";

/// The evidence kind of every entity: the model's `_meta`.
pub const EVIDENCE: &str = "django-meta";

/// What the facts are read from.
pub const AUTHORITY: &str = "django.setup / apps.get_models / Model._meta";

/// The framework the metadata names.
pub const FRAMEWORK: &str = "django";

/// The prefix of a table's ID.
pub const TABLE: &str = "table";
/// The prefix of a column's ID.
pub const COLUMN: &str = "column";
/// The prefix of a key's, an index's or a constraint's ID.
pub const CONSTRAINT: &str = "constraint";

/// A table's link to each of its columns and constraints.
pub const CONTAINS: &str = "contains";
/// A constraint's link to each column it constrains.
pub const CONSTRAINS: &str = "constrains";
/// A foreign key's link to the table it references.
pub const REFERENCES: &str = "references";
/// A key the database enforces, and its column links.
pub const FOREIGN_KEY: &str = "foreign-key";
/// A key Django's ORM alone knows (`db_constraint=False`), and its column links.
pub const RELATION: &str = "relation";

/// What every extraction says it is not.
pub const LIMITATIONS: [&str; 6] = [
    "Desired initialized model registry, not live database state or migration history; no SQL is executed.",
    "ORM connection/cursor access is blocked, including startup hooks. Trusted repository code can still perform arbitrary non-ORM side effects.",
    "Abstract/proxy/swapped models have no separate table; unmanaged and auto-created many-to-many tables are included.",
    "Database types are backend field metadata; routers, backend feature support, generated SQL names, and migration-only objects are not inferred.",
    "onDelete describes Django ORM behavior, not a database ON DELETE action. Defaults are serialized, never evaluated.",
    "Constraint expressions use Django deconstruction, retaining framework field references; values with no stable serialization are recorded as null, never as a memory-address repr.",
];
