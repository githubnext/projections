# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # The statements of Active Record's schema DSL, as `Dsl.active_record` reads them, and the parts of them a
        # team's own declarations reuse: each reads an `Invocation` into a `Dump`, and skips what it can't read.
        module Declarations
          # Table options kept as table data, by their keys in data.
          TABLE_OPTIONS = [%w[comment comment], %w[options options], %w[charset charset], %w[collation collation],
                           %w[temporary temporary], %w[unlogged unlogged]].freeze

          # Index options kept as index data, by their keys in data.
          INDEX_OPTIONS = [%w[where where], %w[using using], %w[order order], %w[length length], %w[opclass opclass],
                           %w[include include], %w[type indexType], %w[nulls_not_distinct nullsNotDistinct],
                           %w[comment comment]].freeze

          # Foreign key options kept as its data, by their keys in data.
          FOREIGN_KEY_OPTIONS = [%w[name name], %w[on_delete onDelete], %w[on_update onUpdate], %w[validate validate],
                                 %w[deferrable deferrable]].freeze

          # A column's options read into its own fields rather than its other options.
          READ = %w[null default primary_key type index].freeze

          module_function

          # Reads the schema in `statements` (`Ruby.parse`'s), from the file `path`, each top-level statement by the
          # declaration `dsl` has for its name: a statement it has none for is skipped. A file without an
          # `ActiveRecord::Schema.define` block fails.
          def read(statements, path, inflections, dsl)
            format, define = definition(statements)
            unless define
              Projections.fail(
                "A schema file has no ActiveRecord::Schema.define block: name the schema files to read with inputs.schemas",
                Diagnostic.new(message: "it isn't a Rails schema file", path:)
              )
            end
            dump = Dump.new(format:, version: version(define.option("version")))
            define.block.body.each { |statement| read_statement(dump, statement, inflections, dsl) }
            dump
          end

          def version(expr)
            return nil unless expr
            return expr.value if expr.kind == :number

            expr.name
          end

          def read_statement(dump, statement, inflections, dsl)
            case statement
            when Ruby::Expr
              call = statement.as_call
              if call && call.receiver.nil?
                declaration = dsl[call.name]
                return declaration.call(dump, Invocation.new(expr: statement, call:, inflections:)) if declaration
              end
              dump.skip(statement.line, statement.text)
            when Ruby::Conditional then dump.skip(statement.line, conditional(statement))
            else dump.skip(statement.line, statement.text)
            end
          end

          # The `ActiveRecord::Schema[7.1].define(version: ...)` call and its format.
          def definition(statements)
            statements.each do |statement|
              next unless statement.is_a?(Ruby::Expr)

              call = statement.as_call
              next unless call && call.name == "define" && call.block && call.receiver

              receiver = call.receiver
              case receiver.kind
              when :const
                return [nil, call] if receiver.value.end_with?("Schema")
              when :other
                head, index = receiver.text.split("[", 2)
                return [index.sub(/\]+\z/, "").strip, call] if index && head.strip.end_with?("Schema")
              end
            end
            [nil, nil]
          end

          # A conditional statement as written: `t.string "x" if ENV["X"]`, or its first line.
          def conditional(statement)
            keyword = statement.negated ? "unless" : "if"
            only = statement.then_body.length == 1 && statement.then_body.first.is_a?(Ruby::Expr) &&
                   statement.else_body.empty?
            only ? "#{statement.then_body.first.text} #{keyword} #{statement.condition}" : "#{keyword} #{statement.condition}"
          end

          def first_name(call)
            call.positional.first&.name
          end

          # `enable_extension "pgcrypto"`: an extension, listed in `metadata.extensions`.
          def enable_extension(dump, invocation)
            expr = invocation.expr
            name = first_name(invocation.call)
            return dump.skip(expr.line, expr.text) unless name

            dump.extensions << Named.new(name:, line: expr.line)
          end

          # `create_enum "status", ["open", "closed"]`: a database enum type.
          def create_enum(dump, invocation)
            expr = invocation.expr
            name = first_name(invocation.call)
            values = invocation.call.positional[1]&.names
            return dump.skip(expr.line, expr.text) unless name && values

            dump.enums << Named.new(name:, line: expr.line, data: {"values" => values})
          end

          # `create_view "name", sql_definition: <<-SQL`, as Scenic dumps one: a view, materialized or not.
          def create_view(dump, invocation)
            expr = invocation.expr
            call = invocation.call
            name = first_name(call)
            return dump.skip(expr.line, expr.text) unless name

            data = {}
            definition = call.option("sql_definition")&.string
            data["definition"] = definition.strip if definition
            materialized = call.option("materialized")
            data["materialized"] = true if materialized&.kind == :bool && materialized.value == true
            dump.tables << Table.new(name:, line: expr.line, view: true, data:)
          end

          # `create_table "name" do |t| ... end`: a table, its columns, indexes and checks, and the foreign keys its
          # references declare.
          def create_table(dump, invocation)
            call = invocation.call
            line = invocation.expr.line
            name = first_name(call)
            return dump.skip(line, "create_table with a computed name") unless name

            table = Table.new(name:, line:)
            TABLE_OPTIONS.each do |option, key|
              value = call.option(option)
              table.data[key] = Values.json(value) if value
            end
            composite = implicit_primary_key(table, call)
            if call.block
              param = call.block.params.first || "t"
              call.block.body.each { |statement| block_statement(dump, table, statement, param, invocation.inflections) }
            end
            table.columns.select { |column| composite.include?(column.name) }.each do |column|
              column.primary_key = true
              column.nullable = false
            end
            keys = table.columns.select(&:primary_key).map(&:name)
            table.constraints.unshift(Constraint.new(kind: "primary-key", columns: keys, line:)) unless keys.empty?
            dump.tables << table
          end

          # Rails' default index name: `index_<table>_on_<a>_and_<b>`.
          def index_name(table, columns)
            "index_#{table}_on_#{columns.join('_and_')}"
          end

          # An index from `t.index` (the table is known) or `add_index` (it is the first argument), or nil.
          def index(table, call, target, line)
            return nil unless target

            case target.kind
            when :array
              columns = target.names
              return nil unless columns
            when :symbol then columns = [target.value]
            when :str
              return nil if target.interpolated

              columns = []
              expression = target.value
            else return nil
            end
            unique = call.option("unique")
            name = call.option("name")&.name || index_name(table, columns)
            data = {}
            data["expression"] = expression if expression
            INDEX_OPTIONS.each do |option, key|
              value = call.option(option)
              data[key] = Values.json(value) if value
            end
            kind = unique&.kind == :bool && unique.value == true ? "unique" : "index"
            Constraint.new(kind:, name:, columns:, line:, data:)
          end

          # `t.check_constraint` and `add_check_constraint`: an expression and its name, or nil.
          def check(call, expression, line)
            expression = expression&.string
            return nil unless expression

            data = {"expression" => expression}
            validate = call.option("validate")
            data["validate"] = Values.json(validate) if validate
            Constraint.new(kind: "check", name: call.option("name")&.name, line:, data:)
          end

          # `add_index "table", ["column"]`: an index on a table the schema creates.
          def add_index(dump, invocation)
            expr = invocation.expr
            call = invocation.call
            table_name, target = call.positional
            table_name = table_name&.name
            return dump.skip(expr.line, expr.text) unless table_name

            index = index(table_name, call, target, expr.line)
            table = dump.table(table_name)
            return dump.skip(expr.line, expr.text) unless index && table

            table.constraints << index
          end

          # `add_check_constraint "table", "expression"`: a check on a table the schema creates.
          def add_check_constraint(dump, invocation)
            expr = invocation.expr
            call = invocation.call
            table_name, expression = call.positional
            table_name = table_name&.name
            return dump.skip(expr.line, expr.text) unless table_name

            check = check(call, expression, expr.line)
            table = dump.table(table_name)
            return dump.skip(expr.line, expr.text) unless check && table

            table.constraints << check
          end

          # A foreign key from `from` to `to`, or nil. Rails' defaults: the column is the singular target table name
          # with `_id`, and the referenced column is `id`.
          def foreign_key(from, to, call, line, inflections)
            column = call.option("column")
            if column
              columns = column.names
              return nil unless columns
            else
              columns = ["#{inflections.singularize(to[((to.rindex('.') || -1) + 1)..])}_id"]
            end
            key = call.option("primary_key")
            if key
              references = key.names
              return nil unless references
            else
              references = ["id"]
            end
            data = {}
            FOREIGN_KEY_OPTIONS.each do |option, field|
              value = call.option(option)
              data[field] = Values.json(value) if value
            end
            ForeignKey.new(from:, to:, columns:, references:, line:, data:)
          end

          # `add_foreign_key "from", "to"`: a foreign key, by Rails' defaults where its options don't say.
          def add_foreign_key(dump, invocation)
            expr = invocation.expr
            names = invocation.call.positional.filter_map(&:name)
            key = names.length == 2 ? foreign_key(*names, invocation.call, expr.line, invocation.inflections) : nil
            return dump.skip(expr.line, expr.text) unless key

            dump.foreign_keys << key
          end

          # The options of a call that aren't read specially, as JSON.
          def remaining(call, read)
            call.pairs.each_with_object({}) do |(key, value), options|
              name = key.name
              options[name] = Values.json(value) if name && !read.include?(name)
            end
          end

          def true?(expr)
            expr&.kind == :bool && expr.value == true
          end

          def false?(expr)
            expr&.kind == :bool && expr.value == false
          end
        end
      end
    end
  end
end

require_relative "declarations/columns"
