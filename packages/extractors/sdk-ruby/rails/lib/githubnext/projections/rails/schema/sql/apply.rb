# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # Applies a dump's statements to the schema so far, as `sql-ddl` applies the ones Rails' schema dumper reads:
          # `CREATE TABLE`, `ALTER TABLE`'s constraints, defaults and identities, a named `CREATE INDEX`, `CREATE VIEW`,
          # `CREATE TYPE ... AS ENUM`, `CREATE EXTENSION` and `COMMENT ON` a table, view, column or index. Rails' own
          # tables, and SQLite's, are read and change nothing.
          class Applier
            # The keywords a column's default ends before, in its definition's text.
            DEFAULT_ENDS = %w[NOT NULL CONSTRAINT CHECK PRIMARY UNIQUE REFERENCES GENERATED COLLATE COMMENT ON
                              AUTO_INCREMENT AUTOINCREMENT CHARACTER INVISIBLE AFTER FIRST].freeze

            # The objects whose `COMMENT ON` is read.
            COMMENTED = ["TABLE", "VIEW", "MATERIALIZED VIEW", "COLUMN", "INDEX"].freeze

            attr_reader :tables, :foreign_keys, :enums, :extensions, :skipped

            def initialize(path, dialect)
              @path = path
              @dialect = dialect
              @tables = []
              @foreign_keys = []
              @enums = []
              @extensions = []
              @skipped = []
              @kinds = Hash.new(0)
            end

            # Applies `statement`; whether it was read. One that wasn't changes nothing.
            def apply(statement)
              ast = statement.ast
              return false unless dumped?(ast)

              @statement = statement
              @tokens = statement.tokens
              case ast
              when Ast::CreateTable then create_table(ast)
              when Ast::AlterTable then alter_table(ast)
              when Ast::CreateIndex then create_index(ast)
              when Ast::CreateView then create_view(ast)
              when Ast::CreateEnum then create_enum(ast)
              when Ast::CreateExtension then create_extension(ast)
              when Ast::Comment then comment(ast)
              end
            end

            # Lists a statement not read: its line, first line and kind.
            def skip(statement)
              @skipped << [statement.line, statement.tokens.first_line]
              @kinds[statement.kind] += 1
            end

            # How many statements weren't read, of which kinds, a table's first: `3 statements aren't read (1 ALTER
            # TABLE, 2 CREATE FUNCTION); metadata.skipped lists each.`
            def unread
              return nil if @skipped.empty?

              kinds = @kinds.sort_by { |kind, _| kind.b }
              tables, others = kinds.partition { |kind, _| Ddl::TABLE_KINDS.include?(kind) }
              listed = (tables + others).map { |kind, count| "#{count} #{kind}" }
              count = @skipped.length
              statements = count == 1 ? "statement isn't" : "statements aren't"
              "#{count} #{statements} read (#{listed.join(', ')}); metadata.skipped lists each."
            end

            # Once every statement is applied: fills in each foreign key that names no columns with its table's primary
            # key, names each table and column as declared, and puts each table's primary key first.
            def finish
              @foreign_keys.each do |key|
                from = table(key.from)
                if from
                  key.from = from.name
                  declared(from, key.columns)
                end
                target = table(key.to)
                next unless target

                key.to = target.name
                key.references = target.primary_key.columns.dup if key.references.empty? && target.primary_key
                declared(target, key.references)
              end
              @tables.each { |table| finish_table(table) }
            end

            private

            def finish_table(table)
              at = table.constraints.index { |constraint| constraint.kind == "primary-key" }
              table.constraints.unshift(table.constraints.delete_at(at)) if at
              spelled = lambda do |name|
                column = table.columns.find { |found| Ddl.same?(found.name, name, table.case_insensitive) }
                column ? column.name : name
              end
              table.constraints.each do |constraint|
                constraint.columns = constraint.columns.map(&spelled)
                Ddl::BY_COLUMN.each do |key|
                  options = constraint.data[key]
                  next unless options.is_a?(Hash)

                  constraint.data[key] = Ddl.sorted(options.to_h { |name, value| [spelled.call(name), value] })
                end
              end
            end

            def declared(table, names)
              names.map! { |name| table.column(name)&.name || name }
            end

            def case_insensitive = @dialect.case_insensitive_tables?

            def find(name) = @tables.index { |table| Ddl.same?(table.name, name, case_insensitive) }

            def table(name)
              at = find(name)
              at && @tables[at]
            end

            def name(object) = Ddl.name(@dialect, object)

            # Rails' own tables, which its schema dumper leaves out, and SQLite's.
            def excluded?(table) = %w[schema_migrations ar_internal_metadata].include?(table) || table.start_with?("sqlite_")

            def dumped?(ast)
              case ast
              when Ast::CreateTable, Ast::AlterTable, Ast::CreateExtension, Ast::CreateView, Ast::CreateEnum then true
              when Ast::CreateIndex then !ast.name.nil?
              when Ast::Comment then COMMENTED.include?(ast.object_type)
              else false
              end
            end

            def line_of(ident) = ident.line.to_i.positive? ? ident.line : @tokens.line

            # Whether an item of a `CREATE TABLE`'s list starts a table constraint rather than a column.
            def constraint_item?(at)
              token = @tokens.tokens[at]
              return false unless token&.word? && token.quote.nil?

              case token.keyword
              when "CONSTRAINT", "PRIMARY", "UNIQUE", "FOREIGN", "CHECK" then true
              when "EXCLUDE" then %i[lparen word].include?(@tokens.tokens[at + 1]&.type)
              when "KEY", "INDEX", "FULLTEXT", "SPATIAL" then @dialect.mysql?
              else false
              end
            end
          end
        end
      end
    end
  end
end

require_relative "apply/tables"
require_relative "apply/constraints"
require_relative "apply/indexes"
require_relative "apply/objects"
