# This file is auto-generated from the current state of the database.

ActiveRecord::Schema.define(version: 2021_03_15_140000) do

  create_table "accounts", charset: "utf8mb4", collation: "utf8mb4_0900_ai_ci", comment: "Customers", force: :cascade do |t|
    t.binary "uuid", limit: 16, null: false
    t.string "name", null: false
    t.string "email", limit: 320, null: false, collation: "utf8mb4_bin"
    t.string "plan", limit: 32, default: "free", null: false
    t.column "status", "enum('active','suspended','closed')", default: "active", null: false
    t.json "settings"
    t.boolean "active", default: true, null: false
    t.integer "level", limit: 1, default: 0, null: false
    t.integer "visits", limit: 2, default: 0, null: false, unsigned: true
    t.integer "rank", limit: 3
    t.integer "logins", default: 0, unsigned: true
    t.decimal "balance", precision: 12, scale: 2, default: "0.0", null: false
    t.float "rating"
    t.float "score", limit: 53, default: 1.5
    t.text "bio"
    t.text "notes", size: :medium
    t.text "archive", size: :long, comment: "Everything they ever wrote"
    t.text "summary", size: :tiny
    t.binary "avatar"
    t.date "born_on"
    t.time "opens_at"
    t.datetime "confirmed_at"
    t.timestamp "seen_at"
    t.virtual "region", type: :string, limit: 2, as: "left(`plan`,2)"
    t.virtual "email_domain", type: :string, as: "substring_index(`email`,_utf8mb4'@',-(1))", stored: true
    t.datetime "created_at", precision: 6, null: false
    t.datetime "updated_at", precision: 6, default: -> { "CURRENT_TIMESTAMP(6)" }, null: false
    t.index ["email"], name: "index_accounts_on_email", unique: true
    t.index ["name"], name: "index_accounts_on_name", length: 20
    t.index ["plan", "status"], name: "index_accounts_on_plan_and_status", order: { status: :desc }
    t.index ["bio", "notes"], name: "index_accounts_on_bio", type: :fulltext
  end

  create_table "teams", id: :integer, options: "ENGINE=MyISAM DEFAULT CHARSET=latin1", force: :cascade do |t|
    t.string "name", limit: 100, null: false
    t.integer "parent_id"
    t.index ["name"], name: "index_teams_on_name", unique: true
    t.index ["parent_id"], name: "index_teams_on_parent_id"
  end

  create_table "memberships", primary_key: ["account_id", "team_id"], options: "ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 ROW_FORMAT=DYNAMIC", force: :cascade do |t|
    t.bigint "account_id", null: false
    t.integer "team_id", null: false
    t.string "role", limit: 20, default: "member", null: false
    t.index ["team_id"], name: "index_memberships_on_team_id"
    t.index ["role"], name: "index_memberships_on_role", using: :hash
  end

  add_foreign_key "memberships", "accounts"
  add_foreign_key "memberships", "teams", name: "memberships_team_fk", on_update: :cascade, on_delete: :nullify
  add_foreign_key "teams", "teams", column: "parent_id"
end
