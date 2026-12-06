defmodule Storefront.Orders.LineItem do
  use Ecto.Schema

  @primary_key false
  @foreign_key_type :binary_id

  schema "line_items" do
    belongs_to :order, Storefront.Orders.Order, primary_key: true
    field :sku, :string, primary_key: true
    belongs_to :product, Storefront.Catalog.Product, foreign_key: :product_sku, references: :sku, type: :string
    field :quantity, :integer, default: 1
    field :unit_price_cents, :integer
  end
end
