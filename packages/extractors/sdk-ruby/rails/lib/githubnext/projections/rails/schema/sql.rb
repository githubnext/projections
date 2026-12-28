# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class SyntaxError < Error
            attr_reader :path, :line, :reason

            def initialize(path, line, reason)
              @path = path
              @line = line
              @reason = reason
              super("#{path}:#{line}: #{reason}")
            end
          end

          module_function

          def read(_source, _path)
            raise NotImplementedError, "SQL"
          end
        end
      end
    end
  end
end
