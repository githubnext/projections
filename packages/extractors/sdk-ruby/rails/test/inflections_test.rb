# frozen_string_literal: true

require_relative "test_helper"
require "githubnext/projections/testing"
require "timeout"
require "tmpdir"

# A repository's own inflection rule that backtracks without end fails the extraction, naming the rule and its
# initializer, rather than publish the names another rule gives in its place, which a faster machine wouldn't.
class InflectionsTest < Minitest::Test
  Projections = GitHubNext::Projections
  Schema = Projections::Rails::Schema

  # A case-insensitive rule folds each character by itself, as the Rust reader's `(?i)` did (Unicode's simple case
  # folding), never a run of them as one, as Ruby's `/i` does: "strasse" doesn't match "straße", nor "ß" "ss", nor
  # `s{2}` "ß", while "STRASSE" still matches "strasse" and "ẞ" "ß". (The Rust reader is gone, so this states what its
  # regular expressions did.)
  def test_a_case_insensitive_rule_folds_each_character_by_itself_as_the_rust_reader_did
    source = <<~RUBY
      ActiveSupport::Inflector.inflections(:en) do |inflect|
        inflect.singular(/^strasse$/i, "street")
        inflect.singular(/^(gru)ß$/i, '\\1sz')
        inflect.singular(/^ba{2}s{2}$/i, "bass")
      end
    RUBY
    inflections = Projections::Rails::Inflections.new.read(Projections::Rails::Ruby.parse(source, "inflections.rb"))
    assert_empty inflections.unread
    assert_equal %w[straße street street], %w[straße strasse STRASSE].map { |word| inflections.singularize(word) }
    assert_equal %w[grusz GRUsz gruss], %w[gruß GRUẞ gruss].map { |word| inflections.singularize(word) }
    assert_equal %w[baß bass], %w[baß BAASS].map { |word| inflections.singularize(word) }
    # Rails' own rules too: `(ss)\z` keeps "ss" but not "ß", which `s\z` doesn't end with either.
    assert_equal %w[glass straße], %w[glass straße].map { |word| Projections::Rails::Inflections.new.singularize(word) }
  end

  # Inline flags fold as the Rust reader's regular expressions read them: a `(?i:…)` group, or the rest of one after
  # `(?i)`, folds each character by itself, and a `(?-i:…)` group or a pattern without `/i` doesn't fold at all.
  def test_a_case_insensitive_group_folds_each_character_by_itself_as_the_rust_reader_did
    source = <<~RUBY
      ActiveSupport::Inflector.inflections(:en) do |inflect|
        inflect.singular(/^(?i:strasse)$/, "street")
        inflect.singular(/^(?i)gasse$/, "lane")
        inflect.singular(/^weg(?-i:LEIN)$/i, "path")
      end
    RUBY
    inflections = Projections::Rails::Inflections.new.read(Projections::Rails::Ruby.parse(source, "inflections.rb"))
    assert_empty inflections.unread
    assert_equal %w[straße street], %w[straße STRASSE].map { |word| inflections.singularize(word) }
    assert_equal %w[gaße lane], %w[gaße GASSE].map { |word| inflections.singularize(word) }
    assert_equal %w[path wegLein], %w[WEGLEIN wegLein].map { |word| inflections.singularize(word) }
  end

  # A `\x` or `\u` escape is the code point it names, as the Rust reader's regular expressions read it (`\xdf` is
  # `ß`, which Ruby reads as a byte), so an escaped letter folds as the letter written out does: neither spelling
  # matches "strasse". An octal escape, which the Rust reader read as a backreference, leaves the rule unread.
  def test_an_escaped_letter_folds_as_the_letter_written_out
    spellings = ['stra\u00dfe', 'stra\u{df}e', 'stra\xdfe', "straße"]
    spellings.each do |spelling|
      source = %(ActiveSupport::Inflector.inflections(:en) do |inflect|\n  inflect.singular(/\\A#{spelling}\\z/i, "street")\nend\n)
      inflections = Projections::Rails::Inflections.new.read(Projections::Rails::Ruby.parse(source, "inflections.rb"))
      assert_empty inflections.unread, spelling
      assert_equal %w[street street strasse], %w[straße STRAẞE strasse].map { |word| inflections.singularize(word) }, spelling
    end
    source = %(ActiveSupport::Inflector.inflections(:en) do |inflect|\n  inflect.singular(/\\Astra\\337e\\z/i, "street")\nend\n)
    inflections = Projections::Rails::Inflections.new.read(Projections::Rails::Ruby.parse(source, "inflections.rb"))
    assert_equal ['inflect.singular(/\Astra\337e\z/i, "street")'], inflections.unread
  end

  def test_an_inflection_rule_that_takes_too_long_fails_the_extraction_naming_it
    Dir.mktmpdir do |root|
      FileUtils.mkdir_p([File.join(root, "config/initializers"), File.join(root, "db")])
      File.write(File.join(root, "config/initializers/inflections.rb"),
                 "ActiveSupport::Inflector.inflections(:en) do |inflect|\n  inflect.singular(/^(a{1,9}){1,30}$/, '\\1')\nend\n")
      table = "#{'a' * 30}bs"
      File.write(File.join(root, "db/schema.rb"), <<~RUBY)
        ActiveRecord::Schema[7.1].define(version: 1) do
          create_table "#{table}" do |t|
          end
          create_table "orders" do |t|
          end
          add_foreign_key "orders", "#{table}"
        end
      RUBY
      previous = $stderr
      $stderr = StringIO.new
      error = begin
        Timeout.timeout(10) do
          assert_raises(StandardError) { Schema.extract(Projections::Testing.fixture_request(root, id: "schema")) }
        end
      ensure
        $stderr = previous
      end

      said = Fixtures.failure(error)
      assert_match(/\AAn inflection rule takes too long to match a table's name/, said.message)
      assert_equal "config/initializers/inflections.rb", said.first.path
      assert_equal "Inflection rule takes too long to match a word: inflect.singular(/^(a{1,9}){1,30}$/, '\\1')", said.first.message
    end
  end
end
