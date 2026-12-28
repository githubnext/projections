ActiveRecord::Schema[7.1].define(version: 1) do
  create_table "cacti"
  create_table "pots" do |t|
    t.bigint "cactus_id"
  end
  add_foreign_key "pots", "cacti"
end
