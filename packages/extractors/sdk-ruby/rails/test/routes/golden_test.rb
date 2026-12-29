# frozen_string_literal: true

require_relative "../test_helper"
require_relative "helpers"

# Every case of the rails-routes corpus (tests/fixtures/corpus/cases.jsonl) and the Rust built-in's output it holds,
# written byte for byte by this library's default composition, or, for a case with `"dsl": "helpers"`, its evaluate
# stage made with a team's helpers (`RouteHelpers`): the extraction, or the failure, and the log, its repository written
# out of repositories.jsonl. `PROJECTIONS_UPDATE_GOLDEN=1` rewrites the outputs in place instead: this test is their
# writer, as the crate's output test compares them in ID order.
class RoutesGoldenTest < Minitest::Test
  include Fixtures

  Routes = GitHubNext::Projections::Rails::Routes

  CASES_FILE = File.join(Fixtures::ROUTES_CORPUS, "cases.jsonl")
  # Read as UTF-8 whatever the locale, as the corpus is written.
  CASES = File.foreach(CASES_FILE, encoding: Encoding::UTF_8).map { |line| JSON.parse(line) }

  # The outputs a case holds.
  OUTPUTS = %w[extraction failure diagnostics].freeze

  # A case as its line in cases.jsonl writes it, its outputs those `written`: its name, repository, inputs and DSL,
  # then the extraction or the failure, and the diagnostics when there are any.
  def self.line(entry, written, log, failed)
    line = entry.except(*OUTPUTS)
    line[failed ? "failure" : "extraction"] = written
    line["diagnostics"] = log unless log.empty?
    JSON.generate(line)
  end

  # Writes the case at `index` with its new outputs into cases.jsonl, every other line as it is.
  def self.record(index, line)
    lines = File.binread(CASES_FILE).force_encoding(Encoding::UTF_8).split("\n")
    lines[index] = line
    File.binwrite(CASES_FILE, "#{lines.join("\n")}\n")
  end

  # The composition a case's `dsl` names: the built-in's, or its evaluate stage made with the helpers.
  def self.composition(dsl)
    case dsl
    when nil then nil
    when "helpers" then ->(options) { Routes.defaults(options).replace(Routes::STAGE_EVALUATE, Routes.evaluate(RouteHelpers.dsl)) }
    else raise ArgumentError, "No DSL #{dsl}"
    end
  end

  CASES.each_with_index do |entry, index|
    define_method("test_#{entry['name'].tr('-', '_')}") do
      compose = RoutesGoldenTest.composition(entry["dsl"])
      written, log, failed = Fixtures.routes_repository(entry["repository"]) do |root|
        request = Fixtures.request(root, entry["inputs"], id: "routes", extractor: "rails-routes")
        Fixtures.output(request) { |given| Routes.extract(given, &compose) }
      end
      if ENV["PROJECTIONS_UPDATE_GOLDEN"] == "1"
        # Recorded, not compared: the capture in memory is the one just replaced.
        RoutesGoldenTest.record(index, RoutesGoldenTest.line(entry, written, log, failed))
        next
      end
      expected = failed ? entry["failure"] : entry["extraction"]
      refute_nil expected, "#{entry['name']} has no #{failed ? 'failure' : 'extraction'}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it"
      assert_equal expected, written, entry["name"]
      assert_equal entry["diagnostics"] || "", log, "#{entry['name']}: diagnostics"
    end
  end
end
