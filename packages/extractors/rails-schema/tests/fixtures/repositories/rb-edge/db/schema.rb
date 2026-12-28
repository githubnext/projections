ActiveRecord::Schema[6.1].define(version: 20200101000000) do
  create_table :symbols, comment: 'Single quotes', force: true do |table|
    table.string :name, default: 'it''s'
    table.string "tab", default: "a\tb"
    table.string "unicode", default: "café ☕"
    table.string "escaped", default: "quote \" and backslash \\"
    table.string "interpolated", default: "#{ENV["X"]}"
    table.integer "big", default: 1_000_000
    table.integer "hex", default: 0x1F
    table.integer "negative", default: -2
    table.float "exponent", default: 1.5e3
    table.float "neg_float", default: -0.25
    table.decimal "rational", default: 3r
    table.string "sym", default: :pending
    table.string "const", default: Float::INFINITY
    table.datetime "now", default: -> { "now()" }
    table.datetime "lambda_word", default: lambda { "CURRENT_TIMESTAMP" }
    table.datetime "proc_word", default: proc { "CURRENT_DATE" }
    table.datetime "computed", default: -> { Time.now }
    table.string "ternary", default: ENV["A"] ? "a" : "b"
    table.string "words", default: %w[x y]
    table.string "pct", default: %q(paren's)
    table.string "regex", default: /a+b/i
    table.string "hash_rockets", default: { "a" => 1, :b => [2, nil] }
    table.string "nested", default: { a: { b: true } }
    table.string "splatted", default: { **base }
    table.column "status", :string, limit: 10, null: false
    table.column "kind", "enum('a','b')"
    table.text "heredoc", default: <<~TEXT
      Line one
        indented
      Line three
    TEXT
    table.string "after_heredoc"
    table.datetime "dt5", precision: 5
    table.timestamp "stamp"
    table.datetime "with_nil", precision: nil
    table.integer "multi_a", "multi_b", null: false
    table.string "label", null: false; table.string "semicolon"
  end

  create_table "dummies", id: :bigint, primary_key: "code", default: nil, force: :cascade do |t|
    t.string "value"
  end

  create_table "plain", id: :integer, limit: 8

  create_table("parens", force: :cascade) { |t| t.string("x", null: false) }

  create_table "multi_line_options",
    force: :cascade,
    comment: "Options on several lines" do |t|
    t.string "a",
      null: false,
      default: "x"
  end

  add_index :symbols, :name, name: :by_name
  add_index "symbols", "lower(name)", name: "symbols_lower_name"
  add_index "symbols", ["big", "hex"], name: "symbols_big_hex", length: { big: 10 }, order: :desc
  add_foreign_key :dummies, :symbols, column: :value, primary_key: :name
end
