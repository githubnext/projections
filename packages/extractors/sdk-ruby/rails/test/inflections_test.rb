# frozen_string_literal: true

require_relative "test_helper"
require "githubnext/projections/testing"
require "timeout"
require "tmpdir"

# A repository's own inflection rule that backtracks without end is unread from the moment it takes too long to match a
# table's name, reported as an unread rule is, and the schema is read on.
class InflectionsTest < Minitest::Test
  Projections = GitHubNext::Projections
  Schema = Projections::Rails::Schema

  def test_an_inflection_rule_that_takes_too_long_is_unread
    Dir.mktmpdir do |root|
      FileUtils.mkdir_p([File.join(root, "config/initializers"), File.join(root, "db")])
      File.write(File.join(root, "config/initializers/inflections.rb"),
                 "ActiveSupport::Inflector.inflections(:en) do |inflect|\n  inflect.singular(/^(a{1,9}){1,30}$/, '\\1')\nend\n")
      table = "#{'a' * 30}bs"
      File.write(File.join(root, "db/schema.rb"), <<~RUBY)
        ActiveRecord::Schema[7.1].define(version: 1) do
          create_table "#{table}" do |t|
          end
          create_table "orders" do |t|
          end
          add_foreign_key "orders", "#{table}"
        end
      RUBY
      log = StringIO.new
      previous = $stderr
      $stderr = log
      extraction = begin
        Timeout.timeout(10) { Schema.extract(Projections::Testing.fixture_request(root, id: "schema")) }
      ensure
        $stderr = previous
      end

      keys = extraction["entities"].map { |entity| entity["id"] }.grep(/foreign-key/)
      assert_equal 1, keys.length
      assert_includes keys.first, "#{'a' * 30}b_id"
      assert_includes log.string, "Inflection rule not read: inflect.singular(/^(a{1,9}){1,30}$/, '\\1')\n"
    end
  end
end
