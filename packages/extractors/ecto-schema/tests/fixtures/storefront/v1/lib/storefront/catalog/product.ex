defmodule Storefront.Catalog.Product do
  use Ecto.Schema

  schema "products" do
    field :sku, :string
    field :title, :string
    field :tags, {:array, :string}, default: []
    field :price_cents, :integer

    timestamps(type: :utc_datetime_usec)
  end
end
