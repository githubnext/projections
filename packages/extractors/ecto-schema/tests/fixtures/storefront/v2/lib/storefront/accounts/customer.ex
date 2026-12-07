defmodule Storefront.Accounts.Customer do
  use Storefront.Schema

  alias Storefront.Accounts.Address
  alias Storefront.Marketing.Segment
  alias Storefront.Orders.Order

  @roles [:shopper, :staff, :admin]

  schema "customers" do
    field :email, :string
    field :name, :string
    field :role, Ecto.Enum, values: @roles, default: :shopper
    field :password, :string, virtual: true, redact: true
    field :hashed_password, :string, redact: true

    embeds_one :address, Address, on_replace: :update
    has_many :orders, Order
    many_to_many :segments, Segment, join_through: "customers_segments", on_replace: :delete

    timestamps()
  end

  def changeset(customer, attrs) do
    customer
    |> cast(attrs, [:email, :name, :role])
    |> validate_required([:email])
    |> unique_constraint(:email)
  end
end
