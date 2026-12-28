ActiveRecord::Schema[7.1].define(version: 2024_06_12_093000) do
  create_table "licenses", force: :cascade do |t|
    t.string "key", limit: 200, null: false
    t.string "email"
    t.bigint "user_id"
    t.datetime "created_at", null: false
    t.index ["key"], name: "index_licenses_on_key", unique: true
    t.index ["user_id"], name: "index_licenses_on_user_id"
  end

  create_table "users", force: :cascade do |t|
    t.string "email", null: false
    t.datetime "created_at", null: false
    t.datetime "updated_at", null: false
    t.index ["email"], name: "index_users_on_email", unique: true
  end

  add_foreign_key "licenses", "users"
end
