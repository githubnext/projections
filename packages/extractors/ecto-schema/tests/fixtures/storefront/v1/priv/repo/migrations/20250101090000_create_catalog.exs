defmodule Storefront.Repo.Migrations.CreateCatalog do
  use Ecto.Migration

  def change do
    create table(:products) do
      add :sku, :string, null: false
      add :title, :string
      add :tags, {:array, :string}, default: []
      add :price_cents, :integer
      timestamps(type: :utc_datetime_usec)
    end

    create unique_index(:products, [:sku])
    create index(:products, [:tags], using: :gin)
  end
end
