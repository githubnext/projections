ActiveRecord::Schema[8.0].define(version: 2025_02_01_100000) do
  create_table "authors", force: :cascade do |t|
    t.string "name", null: false
    t.string "email", limit: 320
    t.text "bio"
    t.float "rating", default: 0.0
    t.boolean "active", default: true, null: false
    t.datetime "created_at", null: false
    t.datetime "updated_at", null: false
    t.index ["email"], name: "index_authors_on_email", unique: true
  end

  create_table "books", force: :cascade do |t|
    t.integer "author_id", null: false
    t.string "title", default: "Untitled", null: false
    t.decimal "price", precision: 10, scale: 2
    t.integer "pages", default: 0
    t.json "metadata", default: {}, null: false
    t.binary "cover"
    t.date "published_on"
    t.string "isbn", limit: 13
    t.virtual "lowered", type: :string, as: "lower(title)"
    t.datetime "created_at", null: false
    t.datetime "updated_at", null: false
    t.index "lower(title)", name: "index_books_on_lower_title"
    t.index ["author_id"], name: "index_books_on_author_id"
    t.index ["isbn"], name: "index_books_on_isbn", unique: true, where: "isbn IS NOT NULL"
    t.check_constraint "price > 0", name: "books_price_positive"
  end

  create_table "taggings", primary_key: ["book_id", "tag"], force: :cascade do |t|
    t.integer "book_id", null: false
    t.string "tag", null: false
  end

  add_foreign_key "books", "authors", on_delete: :cascade
end
