# frozen_string_literal: true

require_relative "test_helper"

# How the Ruby reader reads what both built-ins read: here, a conditional's condition as the Rust reader kept it.
class RubyReaderTest < Minitest::Test
  Ruby = GitHubNext::Projections::Rails::Ruby

  def condition(source)
    Ruby.parse(source, "config/routes.rb").first.condition
  end

  # A condition runs to the end of its line, but for what brackets hold and a line a backslash continues, whose break
  # and indentation stay in its text.
  def test_a_condition_runs_on_past_a_backslash_continued_line
    assert_equal %(ENV["A"] &&\\\n    ENV["B"]), condition(%(if ENV["A"] &&\\\n    ENV["B"]\n  x\nend\n))
    assert_equal %(ENV["A"] &&\\\n   ENV["B"]), condition(%(x if ENV["A"] &&\\\n   ENV["B"]\n))
    assert_equal %(f(a,\n  b)), condition(%(if f(a,\n  b)\n  x\nend\n))
    # A group's quoted text is text: a `)` in a string closes nothing, so the argument list runs on to its own `)`.
    assert_equal %Q{enabled?(")",\n  ENV["FEATURE"])}, condition(%Q{if enabled?(")",\n  ENV["FEATURE"])\n  x\nend\n})
    assert_equal %(ENV["A"]), condition(%Q{if ENV["A"] # (\n  x\nend\n})
    # Without a backslash the line ends it, as it ended the Rust reader's, though Ruby reads on past a trailing `&&`.
    assert_equal %(ENV["A"] &&), condition(%(if ENV["A"] &&\n    ENV["B"]\n  x\nend\n))
  end
end
