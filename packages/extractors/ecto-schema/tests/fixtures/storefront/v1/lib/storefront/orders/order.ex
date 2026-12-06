defmodule Storefront.Orders.Order do
  use Storefront.Schema

  alias Storefront.Accounts.Customer
  alias Storefront.Orders.LineItem

  schema "orders" do
    field :number, :string
    field :total_cents, :integer

    belongs_to :customer, Customer
    has_many :line_items, LineItem

    timestamps(updated_at: false)
  end
end
