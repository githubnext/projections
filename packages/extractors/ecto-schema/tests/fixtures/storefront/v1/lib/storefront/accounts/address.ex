defmodule Storefront.Accounts.Address do
  use Ecto.Schema

  @primary_key false
  embedded_schema do
    field :line1, :string
    field :city, :string
    field :postal_code, :string
    field :country, :string, default: "US"
  end
end
