# frozen_string_literal: true

require "prism"
require_relative "ruby/ast"
require_relative "ruby/condition"
require_relative "ruby/reader"
require_relative "ruby/unbalanced"

module GitHubNext
  module Projections
    module Rails
      module Ruby
        module_function

        # The statements of `source`, read from the file `path` (for messages): `Expr`, `Conditional` and `Other`. Only
        # source Ruby can't parse is an error, a `SyntaxError` naming the file and line.
        def parse(source, path)
          result = Prism.parse(source)
          raise Unbalanced.new(source, path, result.errors).error unless result.errors.empty?

          Reader.new(source).program(result.value)
        end
      end
    end
  end
end
