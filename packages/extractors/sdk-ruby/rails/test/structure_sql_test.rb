# frozen_string_literal: true

require_relative "test_helper"
require "githubnext/projections/testing"
require "tmpdir"

# db/structure.sql where the Ruby reader reads what sqlparser, and so the Rust reader before it, didn't.
class StructureSqlTest < Minitest::Test
  Projections = GitHubNext::Projections
  Schema = Projections::Rails::Schema

  def entities(sql)
    Dir.mktmpdir do |root|
      FileUtils.mkdir_p(File.join(root, "db"))
      File.write(File.join(root, "db/structure.sql"), "--\n-- PostgreSQL database dump\n--\n\n#{sql}")
      previous = $stderr
      $stderr = StringIO.new
      begin
        Schema.extract(Projections::Testing.fixture_request(root, id: "schema"))["entities"].to_h { |entity| [entity["id"], entity["data"]] }
      ensure
        $stderr = previous
      end
    end
  end

  def test_an_operand_right_after_a_geometric_operator_is_read_whole
    read = entities("CREATE TABLE public.plots (\n    area box,\n    CONSTRAINT right_of CHECK ((area &>'(1,1),(0,0)'::box))\n);\n")

    assert_equal "area &>'(1,1),(0,0)'::box", read.fetch("constraint:table%3A%2Fplots/check/right_of")["expression"]
  end

  def test_a_json_default_holding_an_integer_past_a_double_is_its_literal
    literal = %({"limit": 1#{'0' * 400}})
    read = entities("CREATE TABLE public.plots (\n    settings jsonb DEFAULT '#{literal}'::jsonb\n);\n")

    assert_equal literal, read.fetch("column:table%3A%2Fplots/settings")["default"]
  end

  # serde_json, which read a JSON default before, nests 127 levels at most: a deeper default is its literal.
  def test_a_json_default_nested_past_serde_jsons_limit_is_its_literal
    deepest = "#{'[' * 127}#{']' * 127}"
    deeper = "#{'[' * 128}#{']' * 128}"
    read = entities("CREATE TABLE public.plots (\n    a jsonb DEFAULT '#{deepest}'::jsonb,\n    b jsonb DEFAULT '#{deeper}'::jsonb\n);\n")

    nested = read.fetch("column:table%3A%2Fplots/a")["default"]
    126.times { nested = nested.fetch(0) }
    assert_equal [], nested
    assert_equal deeper, read.fetch("column:table%3A%2Fplots/b")["default"]
  end
end
