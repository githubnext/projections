# frozen_string_literal: true

require_relative "test_helper"
require "githubnext/projections/testing"

# The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject, and reads
# with what it was made with.
class FactoriesTest < Minitest::Test
  Projections = GitHubNext::Projections
  Schema = Projections::Rails::Schema
  Testing = Projections::Testing

  FIXTURES = File.join(__dir__, "fixtures")

  def extract(fixture, &compose)
    request = Testing.fixture_request(File.join(FIXTURES, fixture), id: "schema")
    previous = $stderr
    $stderr = StringIO.new
    Schema.extract(request, &compose)
  ensure
    $stderr = previous
  end

  def test_the_files_stage_rejects_what_the_inputs_reject
    [
      [[], nil, {"schemas" => []}],
      [[""], nil, {"schema" => ""}],
      [["db/schema.rb", " "], nil, {"schemas" => ["db/schema.rb", " "]}],
      [nil, "", {"inflections" => ""}],
      [["nope.rb"], "\0", {"schema" => "nope.rb", "inflections" => "\0"}]
    ].each do |schemas, inflections, inputs|
      by_hand = Projections::Pipeline.new([Schema.files(schemas, inflections), Schema.schemas, Schema.entities])
      failure = assert_raises(StandardError, inputs.inspect) { extract("empty") { |_| by_hand } }
      said = Fixtures.failure(failure)
      input = assert_raises(Projections::ExtractorFailedError) { Schema.options({"inputs" => inputs}) }
      assert_equal input.message, said&.message, inputs.inspect
    end
  end

  def test_the_schemas_stage_reads_with_the_dsl_it_was_made_with
    timescale = -> { Schema::Dsl.active_record.define("create_hypertable") { |dump, _| dump.table("metrics").data["hypertable"] = true } }
    hypertable = lambda do |&compose|
      extraction = extract("hypertable", &compose)
      extraction["entities"].find { |entity| entity["kind"] == "table" }["data"]["hypertable"]
    end
    assert_nil hypertable.call { |options| Schema.defaults(options) }
    by_hand = hypertable.call { |_| Projections::Pipeline.new([Schema.files, Schema.schemas(timescale.call), Schema.entities]) }
    assert_equal true, by_hand
    replaced = hypertable.call { |options| Schema.defaults(options).replace(Schema::STAGE_SCHEMAS, Schema.schemas(timescale.call)) }
    assert_equal true, replaced
  end
end
