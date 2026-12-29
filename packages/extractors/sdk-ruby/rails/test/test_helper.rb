# frozen_string_literal: true

require "minitest/autorun"
require "fileutils"
require "json"
require "stringio"
require "tmpdir"
require "githubnext/projections"
require "githubnext/projections/rails"

# What the library's tests share: requests for a revision on disk, and an extraction as the Rust built-in's tests pinned
# it, its items in the order they were drawn.
module Fixtures
  Projections = GitHubNext::Projections
  Schema = GitHubNext::Projections::Rails::Schema

  # The rails-schema crate's fixtures: its golden cases and their goldens.
  ROOT = File.expand_path("../../../rails-schema/tests/fixtures", __dir__)

  # The rails-routes crate's fixtures: the applications whose route tables Rails' own router printed, and its corpus.
  ROUTES = File.expand_path("../../../rails-routes/tests/fixtures", __dir__)

  # The rails-routes corpus: a line per repository, its files, and a line per case, its inputs and the Rust built-in's
  # output (tests/fixtures/README.md).
  ROUTES_CORPUS = File.join(ROUTES, "corpus")

  module_function

  # The rails-routes corpus' repositories, by name: each a list of files, a path and its `text` (or its bytes, as
  # `base64`).
  def routes_repositories
    @routes_repositories ||= File.foreach(File.join(ROUTES_CORPUS, "repositories.jsonl")).to_h do |line|
      repository = JSON.parse(line)
      [repository["name"], repository["files"]]
    end
  end

  # Writes the corpus repository `name` into a new temporary directory, its files byte for byte, and yields the
  # directory, removed after.
  def routes_repository(name)
    Dir.mktmpdir("rails-routes-") do |root|
      routes_repositories.fetch(name).each do |file|
        path = File.join(root, file["path"])
        FileUtils.mkdir_p(File.dirname(path))
        File.binwrite(path, file.key?("base64") ? file["base64"].unpack1("m0") : file["text"])
      end
      yield root
    end
  end

  # A request for the revision in `root`, a directory read as it is, with `inputs`, for the projection `id` of the
  # built-in `extractor`, its repository described by `repository` too (a `scope`, say).
  def request(root, inputs = {}, id: "schema", extractor: "rails-schema", repository: {})
    definition = {"id" => id, "extractor" => extractor, "inputs" => inputs}
    json = {
      "protocolVersion" => 0,
      "projection" => {"id" => id, "definition" => definition},
      "repository" => {"root" => File.expand_path(root), "mode" => "materialized"}.merge(repository),
      "capabilities" => {"trusted" => false, "network" => false}
    }
    Projections::Request.parse(Projections::Json.generate(json), log: StringIO.new)
  end

  # What `extract` (given a request, answering an extraction) writes for `request`, the log, and whether it failed: the
  # extraction with its subject's `presence` and `missingInputs`, as JSON the Rust built-in's writer writes, or the
  # failure the extractor said, as it reads.
  def output(request)
    log = StringIO.new
    previous = $stderr
    $stderr = log
    begin
      extraction = yield request
      finished = request.finish(extraction).to_h
      %w[presence missingInputs].each { |field| extraction[field] = finished[field] if finished.key?(field) }
      ["#{pretty(extraction)}\n", log.string, false]
    rescue StandardError => error
      said = failure(error)
      raise unless said

      ["#{said.message}\n", log.string, true]
    ensure
      $stderr = previous
    end
  end

  # The failure the extractor said: `error`, or one of its causes, that is an `ExtractorFailedError`.
  def failure(error)
    at = error
    at = at.cause until at.nil? || at.is_a?(Projections::ExtractorFailedError)
    at
  end

  # `value` as JSON the Rust built-in's writer writes it: two spaces of indentation, object keys in byte order.
  def pretty(value, indent = "")
    inner = "#{indent}  "
    case value
    when Hash
      return "{}" if value.empty?

      fields = value.keys.sort_by(&:b).map { |key| "#{inner}#{Schema::Text.string(key)}: #{pretty(value[key], inner)}" }
      "{\n#{fields.join(",\n")}\n#{indent}}"
    when Array
      return "[]" if value.empty?

      "[\n#{value.map { |item| "#{inner}#{pretty(item, inner)}" }.join(",\n")}\n#{indent}]"
    else Schema::Text.scalar(value)
    end
  end
end
