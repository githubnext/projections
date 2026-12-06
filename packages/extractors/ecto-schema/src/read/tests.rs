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
