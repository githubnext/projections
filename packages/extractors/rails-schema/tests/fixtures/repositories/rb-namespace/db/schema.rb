ActiveRecord::Schema[8.1].define(version: 2026_01_05_090000) do
  create_schema "billing"
  create_enum "billing.invoice_state", ["draft", "sent"]
  create_table "billing.invoices", force: :cascade do |t|
    t.bigint "customer_id", null: false
    t.enum "state", enum_type: "billing.invoice_state"
  end
  create_table "customers", force: :cascade do |t|
    t.string "name"
  end
  add_foreign_key "billing.invoices", "customers"
end
