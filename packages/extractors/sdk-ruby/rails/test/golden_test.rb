# frozen_string_literal: true

require_relative "test_helper"

# Every golden of the rails-schema crate (tests/fixtures/goldens.json), the Rust built-in's output, written byte for
# byte by this library's default composition: the extraction, or the failure, and the log.
class GoldenTest < Minitest::Test
  include Fixtures

  CASES = Projections::Json.parse(File.read(File.join(Fixtures::ROOT, "goldens.json")))["cases"]

  CASES.each do |entry|
    define_method("test_#{entry['name'].tr('-', '_')}") do
      request = Fixtures.request(File.join(Fixtures::ROOT, entry["repository"]), entry["inputs"])
      written, log = Fixtures.output(request) { |given| Schema.extract(given) }
      goldens = File.join(Fixtures::ROOT, "goldens")
      extraction = File.join(goldens, "#{entry['name']}.json")
      expected = File.exist?(extraction) ? extraction : File.join(goldens, "#{entry['name']}.txt")
      assert_equal File.binread(expected).force_encoding(Encoding::UTF_8), written, expected
      diagnostics = File.join(goldens, "#{entry['name']}.diagnostics.txt")
      assert_equal File.exist?(diagnostics) ? File.read(diagnostics) : "", log, diagnostics
    end
  end
end
