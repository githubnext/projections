defmodule Storefront.Analytics.Event do
  use Ecto.Schema

  @schema_prefix "analytics"
  @primary_key false

  schema "events" do
    field :name, :string
    field :occurred_at, :utc_datetime_usec
    field :properties, {:map, :string}
    field :customer_id, :binary_id
  end
end
