defmodule Storefront.Orders do
  @moduledoc "Places orders; defines no schema."
  alias Storefront.Orders.Order

  def place(%Order{} = order), do: {:ok, %{order | status: :placed}}
end
