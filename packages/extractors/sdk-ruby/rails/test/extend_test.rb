# frozen_string_literal: true

require_relative "test_helper"
require "githubnext/projections/rails"
require "githubnext/projections/testing"

# The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's schema conventions composed on
# top of the built-in's default composition, through the public library alone, without changing the built-in. Its
# stages are the examples the README's "Extending" section shows.
class ExtendTest < Minitest::Test
  Projections = GitHubNext::Projections
  Schema = Projections::Rails::Schema
  Testing = Projections::Testing

  FIXTURES = File.join(__dir__, "fixtures")

  # TimescaleDB's statement: `create_hypertable "table", time_column: "column"` makes the table a hypertable, kept in
  # the table's data.
  def self.timescale
    Schema::Dsl.active_record.define("create_hypertable") do |dump, statement|
      name = statement.call.positional.first&.name
      column = statement.call.option("time_column")&.name
      table = name && dump.table(name)
      if table && column
        table.data["hypertable"] = {"timeColumn" => column}
      else
        dump.skip(statement.expr.line, statement.expr.text)
      end
    end
  end

  # The team's convention: `created_by_id` refers to the user who created the row, without a database constraint.
  def self.authors
    Projections::Stage.new("authors") do |database|
      database.schemas.each do |dump|
        keys = dump.tables.reject(&:view).filter_map do |table|
          # A key the schema already declares stays as declared.
          declared = dump.foreign_keys.any? { |key| key.from == table.name && key.columns == ["created_by_id"] }
          column = table.columns.find { |found| found.name == "created_by_id" }
          next if declared || column.nil?

          Schema::ForeignKey.new(from: table.name, to: "users", columns: [column.name], references: ["id"],
                                 line: column.line, data: {"inferred" => true})
        end
        dump.foreign_keys.concat(keys)
      end
    end
  end

  # The conventions on top of the built-in: its schemas stage made with TimescaleDB's statement, and a stage after it.
  def self.compose(options)
    Schema.defaults(options).replace(Schema::STAGE_SCHEMAS, Schema.schemas(timescale)).after(Schema::STAGE_SCHEMAS, authors)
  end

  def extract(fixture, inputs = {}, &compose)
    request = Testing.fixture_request(File.join(FIXTURES, fixture), inputs:, id: "schema")
    capture { Schema.extract(request, &compose) }
  end

  # Runs the block with the log (standard error) set aside.
  def capture
    previous = $stderr
    $stderr = StringIO.new
    yield
  ensure
    $stderr = previous
  end

  def test_a_teams_schema_conventions_compose_on_the_default
    readings = "table:/readings"
    built_in = -> { extract("extend") }
    extended = -> { extract("extend") { |options| ExtendTest.compose(options) } }
    # The hypertable is the readings table's, the built-in's but its new data.
    composition = Testing.compose(built_in, extended) do |built, changed|
      built["id"] == readings && changed.merge("data" => changed["data"].except("hypertable")) == built
    end
    # The built-in can't know TimescaleDB's statement: it skips it.
    assert_equal 1, composition.built_in["metadata"]["skipped"].length
    assert_empty composition.extraction["metadata"]["skipped"]
    entities = composition.extraction["entities"].to_h { |entity| [entity["id"], entity] }
    assert_equal({"timeColumn" => "recorded_at"}, entities[readings]["data"]["hypertable"])

    # The convention's foreign key, from the column to the user; a key the schema declares isn't added again.
    key = "constraint:table%3A%2Freadings/foreign-key/%5B%22created_by_id%22%5D/table%3A%2Fusers"
    assert_includes composition.added, key
    assert entities[key]["data"]["inferred"]
    assert_equal 10, entities[key]["evidence"][0]["location"]["line"]
    assert_equal 1, (composition.added & entities.keys).length
  end

  # A statement is defined as a `Schema::Declaration` or a block: anything else (a bare `Proc`) is refused when it's
  # defined, not when a revision first uses it.
  def test_a_statement_that_isnt_a_declaration_is_refused_when_defined
    error = assert_raises(ArgumentError) { Schema::Dsl.active_record.define("create_hypertable", ->(_dump, _statement) {}) }
    assert_match(/Schema::Declaration .* or a block, not a Proc/, error.message)
    declaration = Schema::Declaration.new { |_dump, _statement| nil }
    assert_same declaration, Schema::Dsl.active_record.define("create_hypertable", declaration)["create_hypertable"]
  end

  # A DSL made with its declarations defines each as `define` does: a symbol names its statement as a string does, and
  # what isn't a declaration is refused when the DSL is made.
  def test_a_dsl_made_with_declarations_defines_each
    declaration = Schema::Declaration.new { |_dump, _statement| nil }
    assert_same declaration, Schema::Dsl.new(create_hypertable: declaration)["create_hypertable"]
    error = assert_raises(ArgumentError) { Schema::Dsl.new("create_hypertable" => ->(_dump, _statement) {}) }
    assert_match(/not a Proc/, error.message)
  end

  def test_a_composition_naming_a_stage_it_lacks_fails
    error = assert_raises(ArgumentError) { Schema.defaults(Schema::Options.new).after("tables", ExtendTest.authors) }
    assert_includes error.message, "a stage after `tables`, which it doesn't have"
    assert_includes error.message, "rails-schema/files, rails-schema/schemas, rails-schema/entities"
  end

  def test_a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails
    failing = Projections::Stage.new("fails") { raise "an earlier stage failed" }
    error = assert_raises(ArgumentError) do
      extract("empty") do |options|
        Schema.defaults(options).before(Schema::STAGE_FILES, failing).after("tables", ExtendTest.authors)
      end
    end
    assert_includes error.message, "a stage after `tables`, which it doesn't have"
  end

  def test_the_first_missing_stage_is_reported
    error = assert_raises(ArgumentError) do
      Schema.defaults(Schema::Options.new).replace("nope", Projections::Stage.new("mine") { nil }).without("missing nope")
    end
    assert_includes error.message, "a stage in place of `nope`, which it doesn't have"
    refute_includes error.message, "missing nope"
  end

  def test_a_missing_stage_fails_before_a_snapshot_is_read
    inputs = {"snapshot" => "snapshot.json"}
    # The snapshot isn't JSON, so reading it fails, but the composition's failure comes first.
    read = assert_raises(Projections::ExtractorFailedError) { extract("snapshot", inputs) }
    refute_includes read.message, "which it doesn't have"
    error = assert_raises(ArgumentError) do
      extract("snapshot", inputs) { |options| Schema.defaults(options).after("tables", ExtendTest.authors) }
    end
    assert_includes error.message, "a stage after `tables`, which it doesn't have"
  end
end
