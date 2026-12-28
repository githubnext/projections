# frozen_string_literal: true

require_relative "test_helper"

# Every golden of the rails-schema crate (tests/fixtures/goldens.json), the Rust built-in's output, written byte for
# byte by this library's default composition: the extraction, or the failure, and the log. `PROJECTIONS_UPDATE_GOLDEN=1`
# writes them instead: this test is their writer, as the crate's output test compares them in ID order.
class GoldenTest < Minitest::Test
  include Fixtures

  CASES = Projections::Json.parse(File.read(File.join(Fixtures::ROOT, "goldens.json")))["cases"]
  GOLDENS = File.join(Fixtures::ROOT, "goldens")

  # Writes `text` to `path`, or removes it when `text` is nil.
  def self.write(path, text)
    if text
      File.binwrite(path, text)
    elsif File.exist?(path)
      File.delete(path)
    end
  end

  CASES.each do |entry|
    define_method("test_#{entry['name'].tr('-', '_')}") do
      request = Fixtures.request(File.join(Fixtures::ROOT, entry["repository"]), entry["inputs"])
      written, log, failed = Fixtures.output(request) { |given| Schema.extract(given) }
      extraction = File.join(GOLDENS, "#{entry['name']}.json")
      failure = File.join(GOLDENS, "#{entry['name']}.txt")
      diagnostics = File.join(GOLDENS, "#{entry['name']}.diagnostics.txt")
      if ENV["PROJECTIONS_UPDATE_GOLDEN"] == "1"
        GoldenTest.write(extraction, failed ? nil : written)
        GoldenTest.write(failure, failed ? written : nil)
        GoldenTest.write(diagnostics, log.empty? ? nil : log)
      end
      expected = failed ? failure : extraction
      assert File.exist?(expected), "#{expected} doesn't exist; set PROJECTIONS_UPDATE_GOLDEN=1 to write it"
      assert_equal File.binread(expected).force_encoding(Encoding::UTF_8), written, expected
      assert_equal File.exist?(diagnostics) ? File.read(diagnostics) : "", log, diagnostics
    end
  end
end
