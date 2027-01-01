# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # A `db/structure.sql`: the dump Rails writes with the database's own tool (pg_dump, mysqldump or sqlite3's
        # `.schema`) when `config.active_record.schema_format = :sql`, read as the equivalent `db/schema.rb`'s
        # declarations. Each statement is read on its own, so one the reader doesn't know is listed rather than fatal.
        module Sql
          # Text of a SQL file the tokenizer can't read (an unclosed string or comment), and where.
          class SyntaxError < Error
            attr_reader :path, :line, :reason

            def initialize(path, line, reason)
              @path = path
              @line = line
              @reason = reason
              super("#{path}:#{line}: #{reason}")
            end
          end
        end
      end
    end
  end
end

require_relative "sql/dialect"
require_relative "sql/tokenizer"
require_relative "sql/ast"
require_relative "sql/parser/expressions"
require_relative "sql/parser/types"
require_relative "sql/parser/queries"
require_relative "sql/parser/definitions"
require_relative "sql/parser"
require_relative "sql/script"
require_relative "sql/ddl"
require_relative "sql/apply"
require_relative "sql/values"
require_relative "sql/convert"
