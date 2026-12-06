defmodule Storefront.Repo.Migrations.OrderStatusAndSegments do
  use Ecto.Migration

  def up do
    alter table(:orders) do
      add :status, :string, null: false, default: "cart"
      add :currency_code, :string, null: false, default: "USD"
      add :adjustments, :map, default: fragment("'[]'::jsonb")
    end

    create index(:orders, [:status], where: "status <> 'cart'")
    drop index(:customers, [:phone])

    create table(:segments, primary_key: false) do
      add :id, :binary_id, primary_key: true
      add :name, :string, null: false
    end

    create table(:customers_segments, primary_key: false) do
      add :customer_id, references(:customers, type: :binary_id, on_delete: :delete_all)
      add :segment_id, references(:segments, type: :binary_id, on_delete: :delete_all)
    end

    create unique_index(:customers_segments, [:customer_id, :segment_id])
  end

  def down do
    drop table(:customers_segments)
    drop table(:segments)
  end
end
