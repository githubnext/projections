# frozen_string_literal: true

require_relative "test_helper"
require "githubnext/projections/testing"
require "timeout"
require "tmpdir"

# A repository's own inflection rule that backtracks without end fails the extraction, naming the rule and its
# initializer, rather than publish the names another rule gives in its place, which a faster machine wouldn't.
class InflectionsTest < Minitest::Test
  Projections = GitHubNext::Projections
  Schema = Projections::Rails::Schema

  def test_an_inflection_rule_that_takes_too_long_fails_the_extraction_naming_it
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
      previous = $stderr
      $stderr = StringIO.new
      error = begin
        Timeout.timeout(10) do
          assert_raises(StandardError) { Schema.extract(Projections::Testing.fixture_request(root, id: "schema")) }
        end
      ensure
        $stderr = previous
      end

      said = Fixtures.failure(error)
      assert_match(/\AAn inflection rule takes too long to match a table's name/, said.message)
      assert_equal "config/initializers/inflections.rb", said.first.path
      assert_equal "Inflection rule takes too long to match a word: inflect.singular(/^(a{1,9}){1,30}$/, '\\1')", said.first.message
    end
  end
end
