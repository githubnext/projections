ActiveRecord::Schema[7.1].define(version: 1) do
  create_table "metrics", force: :cascade do |t|
    t.datetime "recorded_at"
  end

  create_hypertable "metrics", time_column: "recorded_at"
end
