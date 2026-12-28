ActiveRecord::Schema[7.1].define(version: 1) do
  create_table "a" do |t|
    t.string "x"
    t.string "y" if ENV["Y"]
  end
  execute "CREATE FUNCTION f() ..."
  create_function :f, sql_definition: <<-SQL
    SELECT 1
  SQL
  create_trigger("a_touch", generated: true).on("a").before(:update) do
    "NEW.x := 1;"
  end
end
