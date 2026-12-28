ActiveRecord::Schema[7.1].define(version: 2024_01_01_000000) do
  create_table "cafés", force: :cascade do |t|
    t.string "name"
  end
  create_table "éclairs", force: :cascade do |t|
    t.string "name"
  end
  create_table "room٣s", force: :cascade do |t|
    t.string "name"
  end
  create_table "naïves", force: :cascade do |t|
    t.string "name"
  end
  create_table "orders", force: :cascade do |t|
    t.string "name"
  end
  add_foreign_key "orders", "cafés"
  add_foreign_key "orders", "éclairs"
  add_foreign_key "orders", "room٣s"
  add_foreign_key "orders", "naïves"
end
