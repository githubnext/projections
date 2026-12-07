defmodule Storefront.Orders.Order do
  use Storefront.Schema

  alias Storefront.Accounts.Customer
  alias Storefront.Orders.LineItem

  schema "orders" do
    field :number, :string
    field :status, Ecto.Enum, values: [:cart, :placed, :shipped, :cancelled], default: :cart
    field :total_cents, :integer, default: 0
    field :currency, :string, source: :currency_code

    belongs_to :customer, Customer
    has_many :line_items, LineItem

    embeds_many :adjustments, Adjustment, primary_key: false do
      field :reason, :string
      field :amount_cents, :integer
    end

    if Application.compile_env(:storefront, :gift_cards, false) do
      field :gift_card_code, :string
    end

    timestamps(updated_at: false)
  end
end
