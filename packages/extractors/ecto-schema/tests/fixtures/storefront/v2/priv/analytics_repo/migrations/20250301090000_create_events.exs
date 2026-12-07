defmodule Storefront.AnalyticsRepo.Migrations.CreateEvents do
  use Ecto.Migration

  def change do
    create table(:events, primary_key: false, prefix: "analytics") do
      add :name, :string
      add :occurred_at, :utc_datetime_usec
      add :properties, :map
      add :customer_id, :binary_id
    end

    create index(:events, [:customer_id, :occurred_at], prefix: "analytics")
  end
end
