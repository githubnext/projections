# frozen_string_literal: true

require_relative "test_helper"

class RecordTest < Minitest::Test
  Schema = GitHubNext::Projections::Schema
  Database = GitHubNext::Projections::Domains::Database

  def test_a_record_read_in_place_writes_the_json_it_was_read_from
    json = {"entities" => [{"id" => "a", "kind" => "k", "label" => "A", "colour" => "red"}], "relationships" => []}
    extraction = Schema::Extraction.from_h(json)

    extraction.entities.first.label = "B"
    extraction.entities << Schema::Entity.new(id: "b", kind: "k", label: "B")

    assert_equal "B", json["entities"].first.label
    assert_equal(
      {"entities" => [{"id" => "a", "kind" => "k", "label" => "B", "colour" => "red"},
                      {"id" => "b", "kind" => "k", "label" => "B"}], "relationships" => []},
      extraction.to_h
    )
  end

  def test_nil_removes_a_member_and_required_arrays_start_empty
    entity = Schema::Entity.new(id: "a", kind: "k", label: "A", confidence: Schema::Confidence::DERIVED)
    entity.confidence = nil

    assert_equal({"id" => "a", "kind" => "k", "label" => "A"}, entity.to_h)
    assert_equal({"entities" => [], "relationships" => []}, Schema::Extraction.new.to_h)
  end

  def test_a_field_the_record_has_not_is_refused
    error = assert_raises(ArgumentError) { Schema::Entity.new(colour: "red") }
    assert_equal "A Entity has no field colour", error.message
  end

  def test_a_domain_factory_types_its_kind_and_data
    column = Database.column("column:users.id", "id", Database::ColumnData.new(type: "Int", primary_key: true))

    assert_equal(
      {"id" => "column:users.id", "kind" => "column", "label" => "id", "data" => {"type" => "Int", "primaryKey" => true}},
      column.to_h
    )
  end

  def test_records_with_the_same_json_are_equal
    assert_equal Schema::Location.new(line: 3), Schema::Location.from_h({"line" => 3})
    refute_equal Schema::Location.new(line: 3), Schema::Location.new(line: 4)
  end
end
