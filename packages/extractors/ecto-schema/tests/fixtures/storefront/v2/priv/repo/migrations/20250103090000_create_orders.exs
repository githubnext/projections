defmodule Storefront.Repo.Migrations.CreateOrders do
  use Ecto.Migration

  def change do
    create table(:orders, primary_key: false) do
      add :id, :binary_id, primary_key: true
      add :number, :string, null: false
      add :customer_id, references(:customers, type: :binary_id, on_delete: :nilify_all)
      add :total_cents, :integer, null: false, default: 0
      timestamps(type: :utc_datetime, updated_at: false)
    end

    create unique_index(:orders, [:number])
    create index(:orders, [:customer_id])
    create constraint(:orders, :total_cents_not_negative, check: "total_cents >= 0")

    create table(:line_items, primary_key: false) do
      add :order_id, references(:orders, type: :binary_id), primary_key: true
      add :sku, :string, primary_key: true
      add :product_sku, references(:products, column: :sku, type: :string)
      add :quantity, :integer, null: false, default: 1
    end
  end
end
