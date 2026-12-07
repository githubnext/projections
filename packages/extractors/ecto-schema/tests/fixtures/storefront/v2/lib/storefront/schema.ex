defmodule Storefront.Schema do
  @moduledoc "The defaults every Storefront schema shares."

  defmacro __using__(_options) do
    quote do
      use Ecto.Schema
      import Ecto.Changeset

      @primary_key {:id, :binary_id, autogenerate: true}
      @foreign_key_type :binary_id
      @timestamps_opts [type: :utc_datetime]
    end
  end
end
