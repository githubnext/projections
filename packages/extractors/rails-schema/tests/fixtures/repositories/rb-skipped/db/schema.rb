=begin
A block comment the reader passes over.
=end
ActiveRecord::Schema[7.2].define(version: 2024_08_01_000000) do
  enable_extension "plpgsql"
  create_schema "billing"
  execute "CREATE SEQUENCE shared_seq"
  execute <<~SQL
    CREATE FUNCTION f() RETURNS int AS $$ SELECT 1 $$ LANGUAGE sql;
  SQL

  create_function :touch_updated_at, sql_definition: <<-'SQL'
      CREATE OR REPLACE FUNCTION public.touch_updated_at()
       RETURNS trigger
      AS $function$ BEGIN NEW.updated_at := now(); RETURN NEW; END; $function$
  SQL

  create_table "widgets", force: :cascade do |t|
    t.string "name"
    t.string "kind" unless ENV["NO_KIND"]
    if ENV["WITH_COLOR"]
      t.string "color"
    end
    t.column :size
    t.string
    t.string *%w[a b]
    t.string "dynamic_#{1}"
    other.string "elsewhere"
    t.index
    t.index ["name"], unique: true
    t.check_constraint
    t.foreign_key
    t.unique_constraint
    t.exclusion_constraint "a"
    t.timestamps precision: 3
  end

  create_table TABLE_NAME do |t|
    t.string "x"
  end

  create_table "gadgets", id: { type: :string, limit: 36 } do |t|
    t.references :widget, foreign_key: true, index: { unique: true }
    t.belongs_to :owner, polymorphic: true, index: false
  end

  if Rails.env.production?
    create_table "prod_only" do |t|
    end
  elsif Rails.env.staging?
    create_table "staging_only"
  else
    add_index "widgets", "name"
  end

  unless ENV["CI"] then create_table "local_only" end

  case ENV["DB"]
  when "pg" then enable_extension "hstore"
  end

  def self.helper
    1
  end

  [1, 2].each do |n|
    create_table "t#{n}"
  end

  x = 1
  ActiveRecord::Base.connection.execute("SELECT 1")
  create_trigger("widgets_touch", generated: true, compatibility: 1).
      on("widgets").
      before(:update) do
    "NEW.updated_at := now();"
  end
  add_index "nowhere", ["id"]
  add_index "widgets", ["kind"], where: "kind IS NOT NULL"
  add_index "widgets"
  add_check_constraint "nowhere", "1 = 1"
  add_check_constraint "widgets"
  add_foreign_key "widgets"
  add_foreign_key "widgets", "gadgets", column: some_column
  create_enum "status"
  create_enum :mood, %w[happy sad]
  create_enum "level", %i[low high]
  enable_extension
  create_view
  create_view :plain_view
end
