# This file is auto-generated from the current state of the database. Instead
# of editing this file, please use the migrations feature of Active Record to
# incrementally modify your database, and then regenerate this schema definition.
#
# This file is the source Rails uses to define your schema when running `bin/rails
# db:schema:load`. When creating a new database, `bin/rails db:schema:load` tends to
# be faster and is potentially less error prone than running all of your
# migrations from scratch. Old migrations may fail to apply correctly if those
# migrations use external dependencies or application code.
#
# It's strongly recommended that you check this file into your version control system.

ActiveRecord::Schema[7.1].define(version: 2024_11_04_093000) do
  # These are extensions that must be enabled in order to support this database
  enable_extension "citext"
  enable_extension "pgcrypto"
  enable_extension "plpgsql"

  # Custom types defined in this database.
  # Note that some types may not work with other database engines. Be careful if changing database.
  create_enum "order_status", ["pending", "shipped", "delivered", "cancelled"]

  create_table "accounts", id: :uuid, default: -> { "gen_random_uuid()" }, comment: "A customer or a business", force: :cascade do |t|
    t.string "name", null: false
    t.citext "email", null: false
    t.string "plan", limit: 32, default: "free", null: false, comment: "The billing plan's name"
    t.jsonb "settings", default: {}, null: false
    t.text "tags", default: [], null: false, array: true
    t.integer "flags", default: [1, 2], array: true
    t.boolean "active", default: true, null: false
    t.decimal "balance", precision: 12, scale: 2, default: "0.0", null: false
    t.float "rating"
    t.float "score", limit: 24, default: 1.5
    t.integer "visits", limit: 2, default: 0
    t.bigint "login_count", default: 0, null: false
    t.inet "last_ip"
    t.binary "avatar"
    t.time "opens_at"
    t.interval "trial"
    t.timestamptz "confirmed_at"
    t.datetime "deleted_at"
    t.datetime "legacy_at", precision: nil
    t.datetime "created_at", null: false
    t.datetime "updated_at", null: false
    t.index "lower((email)::text)", name: "index_accounts_on_lower_email", unique: true
    t.index ["name"], name: "index_accounts_on_name", opclass: :varchar_pattern_ops
    t.index ["tags"], name: "index_accounts_on_tags", using: :gin
    t.check_constraint "char_length((name)::text) > 0", name: "accounts_name_present"
  end

  create_table "line_items", force: :cascade do |t|
    t.references "order", null: false, foreign_key: {on_delete: :cascade}
    t.references "product", null: false, index: false
    t.integer "quantity", default: 1, null: false
    t.decimal "unit_price", precision: 10, scale: 2, null: false
    t.index ["order_id", "product_id"], name: "index_line_items_on_order_id_and_product_id", unique: true
    t.check_constraint "quantity > 0", name: "line_items_quantity_positive"
  end

  create_table "orders", force: :cascade do |t|
    t.uuid "account_id", null: false
    t.enum "status", default: "pending", null: false, enum_type: "order_status"
    t.enum "previous_statuses", default: [], enum_type: "order_status", array: true
    t.string "number", null: false
    t.text "notes"
    t.virtual "search", type: :tsvector, as: "to_tsvector('english'::regconfig, COALESCE(notes, ''::text))", stored: true
    t.datetime "placed_at", default: -> { "CURRENT_TIMESTAMP" }, null: false
    t.timestamps
    t.index ["account_id", "placed_at"], name: "index_orders_on_account_id_and_placed_at", order: { placed_at: "DESC NULLS LAST" }
    t.index ["number"], name: "index_orders_on_number", unique: true, include: [:status]
    t.index ["search"], name: "index_orders_on_search", using: :gin
  end

  create_table "products", force: :cascade do |t|
    t.string "sku", limit: 64, null: false
    t.string "title", null: false
    t.decimal "price", precision: 10, scale: 2, null: false
    t.integer "stock", default: 0, null: false
    t.boolean "discontinued", default: false
    t.json "properties"
    t.date "released_on", default: -> { "CURRENT_DATE" }
    t.timestamps
    t.index ["sku"], name: "products_sku_key", unique: true
    t.index ["title"], name: "index_products_on_title_live", where: "(discontinued IS NOT TRUE)", comment: "Titles of products still sold"
  end

  create_table "reservations", force: :cascade do |t|
    t.integer "room_id", null: false
    t.tsrange "during", null: false
    t.exclusion_constraint "room_id WITH =, during WITH &&", using: :gist, name: "no_double_booking"
  end

  create_table "comments", force: :cascade do |t|
    t.references "commentable", polymorphic: true, null: false
    t.references "author", type: :uuid, foreign_key: { to_table: :accounts }
    t.text "body"
    t.timestamps null: true
  end

  create_table "memberships", primary_key: ["account_id", "team_id"], force: :cascade do |t|
    t.uuid "account_id", null: false
    t.bigint "team_id", null: false
    t.string "role", default: "member", null: false
    t.unique_constraint ["account_id", "role"], deferrable: :immediate, name: "memberships_account_role"
  end

  create_table "teams", id: :serial, force: :cascade do |t|
    t.string "name", null: false
  end

  create_table "visits", id: false, force: :cascade do |t|
    t.bigint "account_id"
    t.datetime "at", precision: 3
  end

  add_foreign_key "line_items", "products"
  add_foreign_key "orders", "accounts", on_update: :restrict
  add_foreign_key "memberships", "teams", validate: false
  add_foreign_key "visits", "accounts", column: "account_id", primary_key: "id", name: "visits_account_fk", deferrable: :deferred
  add_check_constraint "products", "price > 0::numeric", name: "products_price_positive", validate: false
  add_index "visits", ["account_id", "at"], name: "index_visits_on_account_id_and_at", order: { at: :desc }

  create_view "active_accounts", sql_definition: <<-SQL
      SELECT accounts.id,
      accounts.name,
      accounts.email
     FROM accounts
    WHERE ((accounts.active = true) AND (accounts.deleted_at IS NULL));
  SQL
  create_view "order_totals", materialized: true, sql_definition: <<~SQL
    SELECT orders.id AS order_id,
      sum(((line_items.quantity)::numeric * line_items.unit_price)) AS total
    FROM (orders
      JOIN line_items ON ((line_items.order_id = orders.id)))
    GROUP BY orders.id;
  SQL
  add_index "order_totals", ["order_id"], name: "index_order_totals_on_order_id", unique: true
end
