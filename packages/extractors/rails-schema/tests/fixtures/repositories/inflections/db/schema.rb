ActiveRecord::Schema[7.1].define(version: 2024_01_01_000000) do
  create_table "people", force: :cascade do |t|
    t.string "name"
  end
  create_table "oxen", force: :cascade do |t|
    t.string "name"
  end
  create_table "fish", force: :cascade do |t|
    t.string "name"
  end
  create_table "cacti", force: :cascade do |t|
    t.string "name"
  end
  create_table "equipment", force: :cascade do |t|
    t.string "name"
  end
  create_table "categories", force: :cascade do |t|
    t.string "name"
  end
  create_table "assignments", force: :cascade do |t|
    t.bigint "person_id"
    t.bigint "ox_id"
    t.bigint "fish_id"
    t.bigint "cactus_id"
    t.bigint "equipment_id"
    t.bigint "category_id"
    t.references "address"
    t.references "status", foreign_key: true
    t.references "mouse", foreign_key: true
  end
  add_foreign_key "assignments", "people"
  add_foreign_key "assignments", "oxen"
  add_foreign_key "assignments", "fish"
  add_foreign_key "assignments", "cacti"
  add_foreign_key "assignments", "equipment"
  add_foreign_key "assignments", "categories"
  add_foreign_key "assignments", "addresses"
  add_foreign_key "assignments", "analyses"
  add_foreign_key "assignments", "matrices"
  add_foreign_key "assignments", "databases"
  add_foreign_key "assignments", "children"
  add_foreign_key "assignments", "billing.wolves"
end
