# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # The columns, keys and constraints of a create_table block, as its statements declare them.
        module Declarations
          module_function

          # A column named `name` of `rails_type`, with the options of `call`.
          def column(name, rails_type, call, line, precise)
            options = remaining(call, READ)
            if %w[datetime timestamp].include?(rails_type)
              if !options.key?("precision")
                # Rails 7.0 made 6 the default precision; `precision: nil` asks for none.
                options["precision"] = 6 if precise
              elsif options["precision"].nil?
                options.delete("precision")
              end
            end
            primary_key = true?(call.option("primary_key"))
            default = call.option("default")
            Column.new(name:, line:, rails_type:, nullable: !primary_key && !false?(call.option("null")), primary_key:,
                       default: default && Values.json(default), options:)
          end

          # The primary key `create_table` adds itself, unless `id: false` or a composite `primary_key:`; answers the
          # composite key's column names.
          def implicit_primary_key(table, call)
            key = call.option("primary_key")
            return key.names || [] if key&.kind == :array

            id = call.option("id")
            return [] if false?(id)

            name = key&.name || "id"
            rails_type = if id.nil? then "bigint"
                         elsif id.kind == :hash && id.get("type") then id.get("type").name || "bigint"
                         else id.name || "bigint"
                         end
            options = {}
            limit = call.option("limit")
            options["limit"] = Values.json(limit) if limit
            default = call.option("default")
            table.columns << Column.new(name:, line: table.line, rails_type:, nullable: false, primary_key: true,
                                        default: default && Values.json(default), options:)
            []
          end

          # `t.references :user`: `user_id` (and `user_type` when polymorphic) and, by default, their index.
          def references(dump, table, call, line, inflections)
            precise = dump.precise_datetimes?
            call.positional.filter_map(&:name).each do |name|
              id_type = call.option("type")&.name || "bigint"
              columns = [column("#{name}_id", id_type, call, line, precise)]
              columns.unshift(column("#{name}_type", "string", call, line, precise)) if true?(call.option("polymorphic"))
              columns.each { |column| column.options.reject! { |key, _| %w[polymorphic foreign_key type].include?(key) } }
              names = columns.map(&:name)
              table.columns.concat(columns)
              unless false?(call.option("index"))
                unique = call.option("index")&.get("unique")
                kind = true?(unique) ? "unique" : "index"
                table.constraints << Constraint.new(kind:, name: "index_#{table.name}_on_#{names.join('_and_')}",
                                                    columns: names, line:)
              end
              key = call.option("foreign_key")
              next if key.nil? || key.kind == :nil || false?(key)

              to = key.get("to_table")&.name || inflections.pluralize(name)
              foreign = foreign_key(table.name, to, call, line, inflections)
              next unless foreign

              foreign.columns = ["#{name}_id"]
              dump.foreign_keys << foreign
            end
          end

          # One statement of a `create_table` block whose table parameter is `param`.
          def block_statement(dump, table, statement, param, inflections)
            return dump.skip(statement.line, conditional(statement)) if statement.is_a?(Ruby::Conditional)
            return dump.skip(statement.line, statement.text) unless statement.is_a?(Ruby::Expr)

            call = statement.as_call
            return dump.skip(statement.line, statement.text) unless call&.receiver && call.receiver.text == param

            line = statement.line
            first = call.positional.first
            constraint = case call.name
                         when "index" then [index(table.name, call, first, line)]
                         when "check_constraint" then [check(call, first, line)]
                         when "unique_constraint", "exclusion_constraint" then [table_constraint(call, first, line)]
                         end
            if constraint
              return constraint.first ? table.constraints << constraint.first : dump.skip(line, statement.text)
            end

            column_statement(dump, table, statement, call, inflections)
          end

          def column_statement(dump, table, statement, call, inflections)
            line = statement.line
            precise = dump.precise_datetimes?
            first = call.positional.first
            case call.name
            when "foreign_key"
              to = first&.name
              key = to && foreign_key(table.name, to, call, line, inflections)
              key ? dump.foreign_keys << key : dump.skip(line, statement.text)
            when "references", "belongs_to" then references(dump, table, call, line, inflections)
            when "timestamps"
              %w[created_at updated_at].each do |name|
                column = column(name, "datetime", call, line, precise)
                column.nullable = true?(call.option("null"))
                table.columns << column
              end
            when "column"
              name = first&.name
              type = call.positional[1]&.name
              name && type ? table.columns << column(name, type, call, line, precise) : dump.skip(line, statement.text)
            else typed_columns(dump, table, statement, call, precise)
            end
          end

          # `t.<type> "a", "b"`: a column of that type for each name.
          def typed_columns(dump, table, statement, call, precise)
            names = call.positional.filter_map(&:name)
            return dump.skip(statement.line, statement.text) if names.empty? || names.length != call.positional.length

            type = call.name == "virtual" ? call.option("type")&.name || "virtual" : call.name
            names.each do |name|
              column = column(name, type, call, statement.line, precise)
              column.options["virtual"] = true if call.name == "virtual"
              table.columns << column
            end
          end

          # `t.unique_constraint ["a", "b"]` or `t.exclusion_constraint "expression"`, or nil.
          def table_constraint(call, first, line)
            return nil unless first

            unique = call.name == "unique_constraint"
            data = remaining(call, ["name"])
            if unique
              columns = first.names
              return nil unless columns
            else
              expression = first.string
              return nil unless expression

              data["expression"] = expression
              columns = []
            end
            Constraint.new(kind: unique ? "unique" : "exclusion", name: call.option("name")&.name, columns:, line:, data:)
          end
        end
      end
    end
  end
end
