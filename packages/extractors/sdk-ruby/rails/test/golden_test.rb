# frozen_string_literal: true

require_relative "test_helper"
require_relative "corpus"
require "tmpdir"

# Every case of the rails-schema crate's differential corpus (tests/fixtures/corpus), the Rust reader's capture, written
# byte for byte by this library's default composition: the extraction, or the failure, and the log, each repository
# materialized into a directory of its own. `PROJECTIONS_UPDATE_GOLDEN=1` rewrites the captures in place instead: this
# test is their writer, as the crate's output test compares them in ID order.
class GoldenTest < Minitest::Test
  include Fixtures

  CASES = Corpus.cases
  REPOSITORIES = Corpus.repositories
  # What each case wrote, by name, for `PROJECTIONS_UPDATE_GOLDEN=1`.
  WRITTEN = {}

  # A case's capture: what the Rust reader wrote.
  CAPTURE = %w[extraction failure diagnostics].freeze

  # With `PROJECTIONS_UPDATE_GOLDEN=1`, each case that ran has its capture rewritten, in place.
  Minitest.after_run do
    next unless ENV["PROJECTIONS_UPDATE_GOLDEN"] == "1" && !WRITTEN.empty?

    Corpus.write_cases(CASES.map { |entry| WRITTEN.key?(entry["name"]) ? entry.except(*CAPTURE).merge(WRITTEN[entry["name"]]) : entry })
  end

  # The output of the case `entry`: what the library writes for its repository and inputs.
  def output(entry)
    if entry.key?("directory")
      return Fixtures.output(Fixtures.request(File.join(Corpus::FIXTURES, entry["directory"]), entry["inputs"])) do |given|
        Schema.extract(given)
      end
    end

    Dir.mktmpdir do |root|
      Corpus.materialize(REPOSITORIES.fetch(entry["repository"]), root)
      Fixtures.output(Fixtures.request(File.realpath(root), entry["inputs"])) { |given| Schema.extract(given) }
    end
  end

  CASES.each do |entry|
    define_method("test_#{entry['name'].tr('-', '_')}") do
      written, log, failed = output(entry)
      captured = failed ? "failure" : "extraction"
      WRITTEN[entry["name"]] = {captured => written, "diagnostics" => (log unless log.empty?)}.compact
      next if ENV["PROJECTIONS_UPDATE_GOLDEN"] == "1"

      assert entry.key?(captured), "#{entry['name']} has no #{captured}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it"
      assert_equal entry[captured], written, "#{entry['name']}'s #{captured}"
      assert_equal entry.fetch("diagnostics", ""), log, "#{entry['name']}'s diagnostics"
    end
  end
end
