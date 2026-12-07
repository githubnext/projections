defmodule Storefront.Marketing.Segment do
  use Storefront.Schema

  schema "segments" do
    field :name, :string
    many_to_many :customers, Storefront.Accounts.Customer, join_through: "customers_segments"
  end
end
