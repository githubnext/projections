# frozen_string_literal: true

require_relative "test_helper"
require "tmpdir"

# The subject's anchors, as the Rust built-in checked them (the Rust SDK's `Context::subject_exists`, read lexically,
# and `subject_matches_any` over the schema files it found): a declared schema path is resolved as a path is, and a
# revision without a schema is absent, within a declared scope too.
class SubjectTest < Minitest::Test
  Projections = GitHubNext::Projections
  Schema = Projections::Rails::Schema

  SCHEMA = "ActiveRecord::Schema[7.1].define(version: 1) do\n  create_table \"users\"\nend\n"

  # The extraction of a repository holding `files` (path to source), with `inputs`, finished as the SDK writes it, and
  # the `repository` fields the request adds (a scope).
  def finished(files, inputs = {}, repository = {})
    Dir.mktmpdir do |root|
      files.each do |path, source|
        FileUtils.mkdir_p(File.dirname(File.join(root, path)))
        File.write(File.join(root, path), source)
      end
      definition = {"id" => "schema", "extractor" => "rails-schema", "inputs" => inputs}
      json = {
        "protocolVersion" => 0,
        "projection" => {"id" => "schema", "definition" => definition},
        "repository" => {"root" => File.realpath(root), "mode" => "materialized"}.merge(repository),
        "capabilities" => {"trusted" => false, "network" => false}
      }
      request = Projections::Request.parse(Projections::Json.generate(json), log: StringIO.new)
      previous = $stderr
      $stderr = StringIO.new
      begin
        extraction = Schema.extract(request)
        finished = request.finish(extraction).to_h
        extraction.merge(finished.slice("presence", "missingInputs"))
      ensure
        $stderr = previous
      end
    end
  end

  def test_a_revision_without_a_schema_is_absent_within_a_declared_scope
    extraction = finished({"db/seeds.rb" => "# Seeds\n", "test/dummy/db/schema.rb" => SCHEMA}, {}, {"scope" => ["db"]})

    assert_equal "absent", extraction["presence"]
    assert_equal %w[**/db/*schema.rb **/db/*structure.sql], extraction["missingInputs"]
    assert_empty extraction["entities"]
  end

  def test_an_ignored_fixture_schema_is_not_the_applications
    extraction = finished("test/dummy/db/schema.rb" => SCHEMA)

    assert_equal "absent", extraction["presence"]
    assert_empty extraction["entities"]
  end

  def test_a_declared_schema_is_resolved_as_a_path_is
    ["db/./schema.rb", "db//schema.rb", "config/../db/schema.rb", "./db/schema.rb"].each do |selected|
      extraction = finished({"db/schema.rb" => SCHEMA}, {"schema" => selected})

      assert_equal "present", extraction["presence"], selected
      assert_includes extraction["entities"].map { |entity| entity["id"] }, "table:/users", selected
      # The evidence and the sources name it as the input does.
      assert_equal [selected], extraction["metadata"]["sources"], selected
    end
  end

  def test_a_declared_schema_the_revision_lacks_is_missing_as_the_input_names_it
    extraction = finished({"db/schema.rb" => SCHEMA}, {"schemas" => ["db/./schema.rb", "./db/../db/queue_schema.rb"]})

    assert_equal "present", extraction["presence"]
    assert_equal ["db/../db/queue_schema.rb"], extraction["missingInputs"]
  end

  def test_a_snapshot_is_resolved_as_a_path_is
    snapshot = Projections::Json.generate({"protocolVersion" => 0, "schema" => "database/v0",
                                           "entities" => [{"id" => "table:/users", "kind" => "table", "label" => "users"}],
                                           "relationships" => []})
    extraction = finished({"exports/schema.json" => snapshot}, {"snapshot" => "exports/./schema.json"})

    assert_equal "present", extraction["presence"]
    assert_equal ["table:/users"], extraction["entities"].map { |entity| entity["id"] }
    assert_equal "exports/./schema.json", extraction["metadata"]["snapshot"]
  end
end
