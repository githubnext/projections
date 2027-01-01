# frozen_string_literal: true

require_relative "test_helper"

class GraphTest < Minitest::Test
  Projections = GitHubNext::Projections

  def test_a_stage_that_draws_in_a_reserved_namespace_fails
    built_in = Projections::Pipeline.new([Projections::Stage.new("services/draw") do |context|
      context.analysis.each { |name| context.graph.entity({id: "service:#{name}", kind: "service", label: name}) }
    end])
    reserved = Projections::Stage.new("team/api") { |context| context.graph.draw({id: "service:x", kind: "s", label: "x"}) }
    context = Projections::Context.new(%w[api db], reserved: ["service"])
    error = assert_raises(Projections::StageFailedError) { built_in.after("services/draw", reserved).run(context) }
    assert_equal 'Namespace "service" is reserved by the built-in', error.cause.message
  end

  def test_a_graph_takes_the_domain_factories_items_and_keeps_their_label_formats
    graph = Projections::Graph.new(["db"])
    column = Projections::Domains::Database.column("team:users.id", "id", Projections::Domains::Database::ColumnData.new(type: "int"))
    column.label_format = Projections::Schema::LabelFormat::TEXT
    graph.draw(column)
    graph.entity({id: "team:users", kind: "table", label: "users"})
    graph.connect(Projections::Domains::Database.foreign_key("fk", "team:users.id", "team:users", Projections::Domains::Database::ForeignKeyData.new))

    assert_equal "text", graph.entities.find { |entity| entity["id"] == "team:users.id" }["labelFormat"]
    assert_equal ["fk"], graph.relationships.map { |relationship| relationship["id"] }
  end

  def test_a_relationship_id_given_as_anything_but_text_is_refused_not_derived
    graph = Projections::Graph.new
    edge = {kind: "calls", from: "a", to: "b"}

    assert_raises(TypeError) { graph.connect(edge.merge(id: false)) }
    assert_equal ["calls:a->b"], graph.connect(edge.merge(id: nil)).relationships.map { |relationship| relationship["id"] }
  end
end
