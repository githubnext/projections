ActiveRecord::Schema[7.1].define(version: 2024_05_01_000000) do
  create_table "licenses", force: :cascade do |t|
    t.string "key", limit: 100, null: false
    t.string "email", null: false
    t.datetime "created_at", null: false
    t.index ["key"], name: "index_licenses_on_key", unique: true
  end
end
