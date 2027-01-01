ActiveRecord::Schema[7.1].define(version: 2024_09_18_101500) do
  enable_extension "timescaledb"

  create_table "users", force: :cascade do |t|
    t.string "email", null: false
  end

  create_table "readings", id: false, force: :cascade do |t|
    t.bigint "sensor_id", null: false
    t.bigint "created_by_id"
    t.float "value"
    t.datetime "recorded_at", null: false
  end

  create_table "notes", force: :cascade do |t|
    t.text "body"
    t.bigint "created_by_id"
  end

  create_hypertable "readings", time_column: "recorded_at", chunk_time_interval: "1 day"
  add_foreign_key "notes", "users", column: "created_by_id"
end
