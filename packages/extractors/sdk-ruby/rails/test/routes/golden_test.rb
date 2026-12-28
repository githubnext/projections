# frozen_string_literal: true

require_relative "../test_helper"
require_relative "helpers"

# Every golden of the rails-routes crate (tests/fixtures/goldens.json), the Rust built-in's output, written byte for byte
# by this library's default composition, or, for a case with `"dsl": "helpers"`, its evaluate stage made with a team's
# helpers (`RouteHelpers`): the extraction, or the failure, and the log. `PROJECTIONS_UPDATE_GOLDEN=1` writes them
# instead: this test is their writer, as the crate's output test compares them in ID order.
class RoutesGoldenTest < Minitest::Test
  include Fixtures

  Routes = GitHubNext::Projections::Rails::Routes

  CASES = Projections::Json.parse(File.read(File.join(Fixtures::ROUTES, "goldens.json")))["cases"]
  GOLDENS = File.join(Fixtures::ROUTES, "goldens")

  # Writes `text` to `path`, or removes it when `text` is nil.
  def self.write(path, text)
    if text
      File.binwrite(path, text)
    elsif File.exist?(path)
      File.delete(path)
    end
  end

  # The composition a case's `dsl` names: the built-in's, or its evaluate stage made with the helpers.
  def self.composition(dsl)
    case dsl
    when nil then nil
    when "helpers" then ->(options) { Routes.defaults(options).replace(Routes::STAGE_EVALUATE, Routes.evaluate(RouteHelpers.dsl)) }
    else raise ArgumentError, "No DSL #{dsl}"
    end
  end

  CASES.each do |entry|
    define_method("test_#{entry['name'].tr('-', '_')}") do
      request = Fixtures.request(File.join(Fixtures::ROUTES, entry["repository"]), entry["inputs"], id: "routes",
                                                                                                    extractor: "rails-routes")
      compose = RoutesGoldenTest.composition(entry["dsl"])
      written, log, failed = Fixtures.output(request) { |given| Routes.extract(given, &compose) }
      extraction = File.join(GOLDENS, "#{entry['name']}.json")
      failure = File.join(GOLDENS, "#{entry['name']}.txt")
      diagnostics = File.join(GOLDENS, "#{entry['name']}.diagnostics.txt")
      if ENV["PROJECTIONS_UPDATE_GOLDEN"] == "1"
        RoutesGoldenTest.write(extraction, failed ? nil : written)
        RoutesGoldenTest.write(failure, failed ? written : nil)
        RoutesGoldenTest.write(diagnostics, log.empty? ? nil : log)
      end
      expected = failed ? failure : extraction
      assert File.exist?(expected), "#{expected} doesn't exist; set PROJECTIONS_UPDATE_GOLDEN=1 to write it"
      assert_equal File.binread(expected).force_encoding(Encoding::UTF_8), written, expected
      assert_equal File.exist?(diagnostics) ? File.read(diagnostics) : "", log, diagnostics
    end
  end
end
