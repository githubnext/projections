# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # CREATE TABLE and its columns: their options and defaults.
          class Applier
            private

            def create_table(create)
              table_name = name(create.name)
              return true if excluded?(table_name)
              return false if create.query || create.like || create.clone

              line = @tokens.line
              exists = !find(table_name).nil?
              return true if exists && create.if_not_exists

              open = @tokens.open(0, @tokens.length)
              close = open && @tokens.closing(open)
              items = close ? @tokens.items(open + 1, close) : []
              column_items, constraint_items = items.partition { |(start, _)| !constraint_item?(start) }
              aligned = column_items.length == create.columns.length && constraint_items.length == create.constraints.length
              data, settings = table_options(create)
              table = Ddl::Table.new(name: table_name, line:, view: false, columns: [], constraints: [], data:, settings:,
                                     case_insensitive: @dialect.case_insensitive_columns?)
              declared = {constraints: [], foreign_keys: [], primary_name: nil}
              create.columns.each_with_index do |definition, at|
                table.columns << column(definition, aligned ? column_items[at] : nil, declared)
              end
              table.constraints = declared[:constraints]
              foreign_keys = declared[:foreign_keys].map do |(column, column_line, key)|
                foreign_key(table_name, key, [column], column_line, false)
              end
              keys = table.columns.select(&:primary_key).map(&:name)
              unless keys.empty?
                table.constraints.unshift(primary(keys, line).tap { |key| key.name = declared[:primary_name] })
              end
              create.constraints.each_with_index do |constraint, at|
                item = aligned ? constraint_items[at] : nil
                item_line = item ? @tokens.tokens[item.first].line : line
                declaration = self.constraint(table_name, constraint, item, false, item_line)
                return false unless declaration

                declare(table, foreign_keys, declaration)
              end
              sqlite_keys(table)
              drop_table(table_name) if exists
              name_created_primary(table)
              @tables << table
              @foreign_keys.concat(foreign_keys)
              true
            end

            # The options of `CREATE TABLE`: `temporary`, `unlogged`, SQLite's `withoutRowid` and `strict`, and MySQL's
            # charset, collation and comment, as data; the rest, as written, as settings.
            def table_options(create)
              data = {}
              data["temporary"] = true if create.temporary
              data["unlogged"] = true if create.unlogged
              settings = []
              create.options.each do |option|
                case option.kind
                when :comment then data["comment"] = option.value
                when :key_value
                  case option.key.upcase(:ascii)
                  when "DEFAULT CHARSET", "CHARSET", "DEFAULT CHARACTER SET", "CHARACTER SET"
                    data["charset"] = option_text(option.value)
                  when "DEFAULT COLLATE", "COLLATE" then data["collation"] = option_text(option.value)
                  when "AUTO_INCREMENT" then nil
                  else settings << "#{option.key}=#{option.value}"
                  end
                when :named then settings << "#{option.key}=#{option.value}"
                else settings << option.value
                end
              end
              create.sqlite_options.each do |option|
                data[option == :without_rowid ? "withoutRowid" : "strict"] = true
              end
              [Ddl.sorted(data), settings]
            end

            def option_text(value)
              literal = value.is_a?(Ast::Value) ? value : nil
              return literal.value if literal&.text? && %i[string double_string].include?(literal.kind)

              value.to_s
            end

            # SQLite's rule for which primary-key columns may hold NULL: none in a `WITHOUT ROWID` table or an `INTEGER
            # PRIMARY KEY`, the others only when declared `NOT NULL`.
            def sqlite_keys(table)
              return unless @dialect.sqlite?

              keys = table.primary_key&.columns || []
              rowid = keys.length == 1 && table.column(keys.first)&.data_type.to_s.casecmp?("INTEGER")
              return unless table.data.key?("withoutRowid") || rowid

              table.columns.each do |column|
                column.nullable = false if keys.any? { |key| table.same?(key, column.name) }
              end
            end

            def primary(columns, line)
              Ddl::Constraint.new(kind: "primary-key", name: nil, columns:, line:, data: {})
            end

            def column(definition, item, declared)
              column = Ddl::Column.new(name: definition.name.value, line: line_of(definition.name),
                                       data_type: definition.data_type, nullable: true, primary_key: false,
                                       options: {})
              column_options(column, definition.options, item, declared)
              column.options = Ddl.sorted(column.options)
              column
            end

            # The keyword `word` in a column's item, and the item's end.
            def after(item, word)
              return nil unless item

              at = @tokens.find_keyword(item[0], item[1], word)
              at && [at, item[1]]
            end

            def column_options(column, options, item, declared)
              options.each do |option|
                name = option.name&.value
                case option.kind
                when :null then column.nullable = true
                when :not_null then column.nullable = false
                when :default then set_default(column, option.value, default_text(item), name)
                when :primary_key
                  column.primary_key = true
                  column.nullable = false unless @dialect.sqlite?
                  declared[:primary_name] = name || declared[:primary_name]
                when :unique
                  declared[:constraints] << Ddl::Constraint.new(kind: "unique", name:, columns: [column.name],
                                                                line: column.line, data: {})
                when :foreign_key
                  key = option.value
                  key = key.with(name: option.name) if option.name
                  declared[:foreign_keys] << [column.name, column.line, key]
                when :check then declared[:constraints] << column_check(column, option, item, name)
                when :comment then column.options["comment"] = option.value
                when :collation then column.options["collation"] = Ddl.joined(option.value)
                when :auto_increment then column.identity = :auto_increment
                when :generated
                  expression, stored = option.value
                  found = after(item, "GENERATED")
                  text = found && (open = @tokens.open(*found)) && @tokens.inside(open, false)
                  column.generated = {expression: text || expression.to_s, stored:}
                when :identity then column.identity = :identity
                end
              end
            end

            def default_text(item)
              found = after(item, "DEFAULT")
              return nil unless found

              at, finish = found
              stop = @tokens.find(at + 2, finish) { |token| DEFAULT_ENDS.include?(token.keyword) } || finish
              @tokens.text(at + 1, stop - 1)
            end

            def column_check(column, option, item, name)
              nested = option.value.is_a?(Ast::Nested)
              found = after(item, "CHECK")
              text = found && (open = @tokens.open(*found)) && @tokens.inside(open, nested)
              Ddl::Constraint.new(kind: "check", name:, columns: [], line: column.line,
                                  data: {"expression" => text || option.value.to_s})
            end

            # Sets a column's default: none for `NULL`, its sequence for a sequence's next value, else the expression
            # and its text.
            def set_default(column, expr, text, _name)
              sequence = Values.sequence?(expr)
              column.identity = nil if column.identity == :sequence && !sequence
              if Values.null?(expr)
                column.default = nil
              elsif sequence
                column.default = nil
                column.identity ||= :sequence
              else
                column.default = Ddl::Default.new(expr:, text: text || expr.to_s)
              end
            end
          end
        end
      end
    end
  end
end
