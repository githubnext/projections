# frozen_string_literal: true

require_relative "test_helper"
require "githubnext/projections/testing"
require "tmpdir"

# Ruby literals as the Rust reader read them into column data.
class ValuesTest < Minitest::Test
  Projections = GitHubNext::Projections
  Values = Projections::Rails::Schema::Values

  # A number written with a radix prefix, in either case, is its text, as Rust's `f64` parsing left it; a decimal one
  # is a number.
  def test_a_radix_prefix_in_either_case_keeps_a_number_as_written
    assert_equal %w[0x10 0X10 0b1 0B1 0o7 0O7], %w[0x10 0X10 0b1 0B1 0o7 0O7].map { |text| Values.number(text) }
    assert_equal [16, 1000.0, 1000.0, 1.5], %w[16 1e3 1E3 1.5].map { |text| Values.number(text) }
  end

  def test_an_uppercase_hexadecimal_default_is_its_literal_in_the_column
    Dir.mktmpdir do |root|
      FileUtils.mkdir_p(File.join(root, "db"))
      File.write(File.join(root, "db/schema.rb"), <<~RUBY)
        ActiveRecord::Schema[7.1].define(version: 1) do
          create_table "flags" do |t|
            t.integer "lower", default: 0x10
            t.integer "upper", default: 0X10
          end
        end
      RUBY
      columns = Projections::Rails::Schema.extract(Projections::Testing.fixture_request(root, id: "schema"))["entities"]
                                          .to_h { |entity| [entity["id"], entity["data"]] }
      assert_equal %w[0x10 0X10], %w[lower upper].map { |name| columns.fetch("column:table%3A%2Fflags/#{name}")["default"] }
    end
  end
end
