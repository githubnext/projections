//! `storefront/v1` and `v2` are a Phoenix storefront's Ecto schemas and
//! migrations a few changes apart: v2 adds order statuses, an inline embed,
//! customer segments (a many-to-many through a join table no schema maps) and
//! an analytics event in its own prefix, and drops a customer column and its
//! index. Most schemas `use Storefront.Schema`, whose `__using__` sets binary
//! IDs and UTC timestamps. The renderer scenario's fixtures are the golden extractions; regenerate them with
//! `PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-ecto-schema`.

use projections_extractor_ecto_schema::collect;
use projections_extractor_sdk::testing::{self, golden};
use projections_extractor_sdk::{normalize_extraction, repository_files};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").canonicalize().unwrap()
}

fn extract(root: &Path, inputs: Value) -> Value {
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "database", "extractor": "ecto-schema", "inputs": inputs});
    testing::extract(&testing::context(root, definition).with_files(files), collect).unwrap()
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == id)
        .unwrap_or_else(|| panic!("no {id}"))
}

fn ids<'a>(extraction: &'a Value, kind: &str) -> Vec<&'a str> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == kind)
        .map(|entity| entity["id"].as_str().unwrap())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn relationships<'a>(extraction: &'a Value, kind: &str) -> Vec<(&'a str, &'a str)> {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|relationship| relationship["kind"] == kind)
        .map(|relationship| (relationship["from"].as_str().unwrap(), relationship["to"].as_str().unwrap()))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[test]
fn reads_schemas_their_keys_associations_and_migration_indexes() {
    let extraction = extract(&fixtures().join("storefront/v2"), json!({}));
    assert_eq!(extraction["presence"], "present");
    assert_eq!(
        ids(&extraction, "table"),
        [
            "embedded:Storefront.Accounts.Address",
            "embedded:Storefront.Orders.Order.Adjustment",
            "table:/customers",
            "table:/line_items",
            "table:/orders",
            "table:/products",
            "table:/segments",
            "table:analytics/events",
        ]
    );
    // `use Storefront.Schema` gives customers a binary ID and UTC timestamps; a virtual field is no column.
    let columns = |table: &str| -> Vec<(String, String)> {
        extraction["entities"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "column" && e["data"]["table"] == table)
            .map(|e| {
                (
                    e["label"].as_str().unwrap().to_owned(),
                    e["data"]["type"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    assert_eq!(
        columns("table:/customers"),
        [
            ("id", ":binary_id"),
            ("email", ":string"),
            ("name", ":string"),
            ("role", "Ecto.Enum"),
            ("hashed_password", ":string"),
            ("address", "embeds_one Storefront.Accounts.Address"),
            ("inserted_at", ":utc_datetime"),
            ("updated_at", ":utc_datetime"),
        ]
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
    // A field's source is its column; `updated_at: false` leaves one timestamp.
    assert_eq!(
        columns("table:/orders"),
        [
            ("id", ":binary_id"),
            ("number", ":string"),
            ("status", "Ecto.Enum"),
            ("total_cents", ":integer"),
            ("currency_code", ":string"),
            ("customer_id", ":binary_id"),
            ("adjustments", "embeds_many Storefront.Orders.Order.Adjustment"),
            ("gift_card_code", ":string"),
            ("inserted_at", ":utc_datetime"),
        ]
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
    let status = entity(&extraction, "column:table%3A%2Fcustomers/role");
    assert_eq!(status["data"]["values"], "@roles");
    assert_eq!(status["data"]["default"], ":shopper");
    assert_eq!(
        entity(&extraction, "column:table%3A%2Forders/currency_code")["data"]["field"],
        "currency"
    );
    assert_eq!(
        entity(&extraction, "column:table%3A%2Forders/gift_card_code")["data"]["conditions"],
        json!(["if Application.compile_env(:storefront, :gift_cards, false)"])
    );
    // Composite keys, and a belongs_to that references a column other than the key.
    assert_eq!(
        entity(
            &extraction,
            "constraint:table%3A%2Fline_items/primary-key/%5B%22order_id%22%2C%22sku%22%5D"
        )["data"]["columns"],
        json!(["order_id", "sku"])
    );
    let keys = relationships(&extraction, "foreign-key");
    assert!(keys.contains(&("column:table%3A%2Fline_items/product_sku", "column:table%3A%2Fproducts/sku")));
    assert!(keys.contains(&("column:table%3A%2Forders/customer_id", "column:table%3A%2Fcustomers/id")));
    assert_eq!(
        relationships(&extraction, "many-to-many"),
        [("table:/customers", "table:/segments")]
    );
    assert_eq!(
        relationships(&extraction, "relation"),
        [
            ("table:/customers", "embedded:Storefront.Accounts.Address"),
            ("table:/orders", "embedded:Storefront.Orders.Order.Adjustment")
        ]
    );
    // Migrations: created, dropped and prefixed indexes, a check, and an index on a table no schema maps.
    let mut constraints: Vec<&str> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "constraint" && e["data"]["type"] != "primary-key" && e["data"]["type"] != "foreign-key")
        .map(|e| e["label"].as_str().unwrap())
        .collect();
    constraints.sort();
    assert_eq!(
        constraints,
        [
            "customers_email_index",
            "events_customer_id_occurred_at_index",
            "orders_customer_id_index",
            "orders_number_index",
            "orders_status_index",
            "products_sku_index",
            "products_tags_index",
            "total_cents_not_negative",
        ]
    );
    assert_eq!(
        entity(&extraction, "constraint:table%3A%2Forders/index/orders_status_index")["data"]["where"],
        "status <> 'cart'"
    );
    let skipped: Vec<&str> = extraction["metadata"]["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["reason"].as_str().unwrap())
        .collect();
    assert_eq!(
        skipped,
        [
            "SQL the migration executes isn't read",
            "unique customers_segments_customer_id_segment_id_index is on customers_segments, which no schema maps"
        ]
    );
}

#[test]
fn has_many_adds_the_foreign_key_a_related_schema_declares_only_as_a_field() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("lib/blog")).unwrap();
    fs::write(
        root.path().join("lib/blog/post.ex"),
        r#"defmodule Blog.Post do
  use Ecto.Schema
  schema "posts" do
    has_many :comments, Blog.Comment
    has_one :cover, Blog.Image, foreign_key: :owner_id
  end
end

defmodule Blog.Comment do
  use Ecto.Schema
  schema "comments" do
    field :post_id, :id
  end
end

defmodule Blog.Image do
  use Ecto.Schema
  schema "images" do
    belongs_to :owner, Blog.Post
  end
end
"#,
    )
    .unwrap();
    let extraction = extract(root.path(), json!({}));
    assert_eq!(
        relationships(&extraction, "foreign-key"),
        [
            ("column:table%3A%2Fcomments/post_id", "column:table%3A%2Fposts/id"),
            ("column:table%3A%2Fimages/owner_id", "column:table%3A%2Fposts/id"),
        ]
    );
    assert_eq!(
        entity(&extraction, "table:/posts")["data"]["associations"],
        json!([
            "has_many :comments, Blog.Comment",
            "has_one :cover, Blog.Image, foreign_key: :owner_id"
        ])
    );
}

#[test]
fn a_revision_without_schemas_is_absent_and_migrations_can_be_left_out() {
    let empty = tempfile::tempdir().unwrap();
    fs::create_dir_all(empty.path().join("lib/shop")).unwrap();
    fs::write(empty.path().join("lib/shop/application.ex"), "defmodule Shop.Application do\nend\n").unwrap();
    let absent = extract(empty.path(), json!({}));
    assert_eq!(absent["presence"], "absent");
    assert_eq!(absent["entities"], json!([]));
    let without = extract(&fixtures().join("storefront/v2"), json!({"migrations": false}));
    assert!(
        ids(&without, "constraint")
            .iter()
            .all(|id| id.contains("primary-key") || id.contains("foreign-key"))
    );
    let only = extract(&fixtures().join("storefront/v2"), json!({"paths": ["lib/storefront/catalog"]}));
    assert_eq!(ids(&only, "table"), ["table:/products"]);
}

#[test]
fn foreign_keys_follow_source_columns_and_paths_keep_shared_defaults() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("lib/shop")).unwrap();
    fs::write(
        root.path().join("lib/shop/models.ex"),
        r#"defmodule Shop.Customer do
  use Ecto.Schema
  schema("customers") do
    field :code, :string, source: :customer_code
  end
end

defmodule Shop.Order do
  use Ecto.Schema
  schema(
    "orders"
  ) do
    belongs_to :customer, Shop.Customer, source: :customer_uuid
    belongs_to :buyer, Shop.Customer, foreign_key: :buyer_code, define_field: false, references: :code
    field :buyer_code, :string, source: :buyer_ref
  end
end
"#,
    )
    .unwrap();
    let extraction = extract(root.path(), json!({}));
    let keys = relationships(&extraction, "foreign-key");
    assert_eq!(
        keys,
        [
            ("column:table%3A%2Forders/buyer_ref", "column:table%3A%2Fcustomers/customer_code"),
            ("column:table%3A%2Forders/customer_uuid", "column:table%3A%2Fcustomers/id"),
        ]
    );
    // Narrowed to orders, the shared `use Storefront.Schema` still gives binary IDs; `./` and `paths: []` are handled.
    let orders = extract(&fixtures().join("storefront/v2"), json!({"paths": ["./lib/storefront/orders"]}));
    assert_eq!(entity(&orders, "column:table%3A%2Forders/id")["data"]["type"], ":binary_id");
    let files = repository_files(root.path()).unwrap();
    let definition = json!({"id": "database", "extractor": "ecto-schema", "inputs": {"paths": []}});
    let error = testing::extract(&testing::context(root.path(), definition).with_files(files), collect).unwrap_err();
    assert!(error.to_string().contains("at least one"), "{error}");
}

#[test]
fn using_macros_bring_aliases_and_the_modules_they_use() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("lib/shop")).unwrap();
    fs::write(
        root.path().join("lib/shop/schema.ex"),
        r#"defmodule Shop.Schema do
  defmacro __using__(which) when is_atom(which) do
    quote do
      use Ecto.Schema
      @timestamps_opts [type: :utc_datetime_usec]
      use Shop.Shared
    end
  end
end

defmodule Shop.Shared do
  defmacro __using__(_opts) do
    quote do
      alias Shop.{Accounts.User, Billing.Invoice}
    end
  end
end
"#,
    )
    .unwrap();
    fs::write(
        root.path().join("lib/shop/models.ex"),
        r#"defmodule Shop.Accounts.User do
  use Shop.Schema
  schema "users" do
    has_many :invoices, Invoice
  end
end

defmodule Shop.Billing.Invoice do
  use Shop.Schema
  schema "invoices" do
    belongs_to :user, User
    timestamps()
  end
end
"#,
    )
    .unwrap();
    let extraction = extract(root.path(), json!({}));
    assert_eq!(
        relationships(&extraction, "foreign-key"),
        [("column:table%3A%2Finvoices/user_id", "column:table%3A%2Fusers/id")]
    );
    assert_eq!(
        entity(&extraction, "column:table%3A%2Finvoices/inserted_at")["data"]["type"],
        ":utc_datetime_usec"
    );
}

/// The `database` renderer's scenario fixtures are these revisions' extractions, as the runner normalizes them.
#[test]
fn the_database_renderer_scenario_is_this_extractor_s_output() {
    let renderer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../renderers/database/fixtures");
    for (revision, name) in [("v1", "ecto-storefront-before.json"), ("v2", "ecto-storefront-after.json")] {
        let extraction = normalize_extraction(&extract(&fixtures().join("storefront").join(revision), json!({}))).unwrap();
        golden(&renderer.join(name), &extraction);
    }
}
