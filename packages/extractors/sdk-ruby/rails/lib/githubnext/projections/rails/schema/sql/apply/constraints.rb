# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # ALTER TABLE and the keys, checks and foreign keys it and CREATE TABLE add.
          class Applier
            private

            def alter_table(alter)
              named = name(alter.name)
              return true if excluded?(named)

              at = find(named)
              return false unless at

              table_name = @tables[at].name
              before = alter.operations.length > 1 ? snapshot(at) : nil
              items = @tokens.items(0, @tokens.length)
              aligned = items.length == alter.operations.length
              alter.operations.each_with_index do |operation, index|
                next if alter_operation(table_name, operation, aligned ? items[index] : nil, @tokens.line)

                restore(at, before) if before
                return false
              end
              true
            end

            def snapshot(at) = Marshal.load(Marshal.dump([@tables[at], @foreign_keys]))

            def restore(at, before)
              @tables[at], @foreign_keys = before
            end

            def alter_operation(table_name, operation, item, line)
              case operation.kind
              when :add_constraint then add_constraint(table_name, operation.constraint, item, operation.not_valid, line)
              when :set_default, :add_generated then alter_column(table_name, operation, item)
              end
            end

            def alter_column(table_name, operation, item)
              text = nil
              if item
                at = @tokens.find_keyword(item[0], item[1], "DEFAULT")
                text = at && @tokens.text(at + 1, item[1] - 1)
              end
              column = table(table_name)&.columns&.find do |found|
                Ddl.same?(found.name, operation.column.value, table(table_name).case_insensitive)
              end
              return false unless column

              if operation.kind == :set_default
                set_default(column, operation.value, text, nil)
              else
                column.identity = :identity
              end
              true
            end

            def add_constraint(table_name, constraint, item, not_valid, line)
              declaration = self.constraint(table_name, constraint, item, not_valid, line)
              return false unless declaration

              kind, value = declaration
              name_primary(table_name, value, []) if kind == :primary_key
              at = find(table_name)
              return false unless at

              target = @tables[at]
              declare(target, @foreign_keys, declaration)
              target.constraints.rotate!(1) if @dialect.postgres? && kind == :primary_key
              true
            end

            # Adds what a declaration declares to `table`, its foreign key to `foreign_keys`. A primary key makes its
            # columns NOT NULL, but in SQLite, and replaces the table's other one.
            def declare(table, foreign_keys, declaration)
              kind, value = declaration
              case kind
              when :primary_key
                table.columns.each do |column|
                  next unless value.columns.any? { |name| table.same?(name, column.name) }

                  column.primary_key = true
                  column.nullable = false unless @dialect.sqlite?
                end
                table.constraints.reject! { |constraint| constraint.kind == "primary-key" }
                table.constraints.unshift(value)
              when :constraint then table.constraints << value
              when :foreign_key then foreign_keys << value
              end
            end

            # What a table constraint declares (`[:primary_key, constraint]`, `[:constraint, constraint]` or
            # `[:foreign_key, key]`), whose text is `item` of the statement's tokens; nil when it isn't read.
            def constraint(table_name, constraint, item, not_valid, line)
              inside = lambda do |word, unwrap|
                found = after(item, word)
                found && (open = @tokens.open(*found)) && @tokens.inside(open, unwrap)
              end
              open_after = lambda do |word|
                found = after(item, word)
                found && @tokens.open(*found)
              end
              item_open = item && @tokens.open(*item)
              data = {}
              case constraint.kind
              when :primary_key
                columns, options = key_columns(constraint.columns)
                return nil unless columns

                key = primary(columns, line)
                key.name = constraint.name&.value
                key.data = options
                [:primary_key, key]
              when :foreign_key
                [:foreign_key, foreign_key(table_name, constraint, constraint.columns.map(&:value), line, not_valid)]
              when :unique
                columns, data = index_columns(constraint.columns, open_after.call("UNIQUE"))
                deferrable(constraint.characteristics, data)
                data["nullsNotDistinct"] = true if constraint.nulls_not_distinct
                name = (constraint.name || constraint.index_name)&.value
                [:constraint, built("unique", name, columns, line, data)]
              when :index
                columns, data = index_columns(constraint.columns, item_open)
                data["using"] = constraint.using.downcase(:ascii) if constraint.using && constraint.using != "BTREE"
                [:constraint, built("index", constraint.name&.value, columns, line, data)]
              when :fulltext, :spatial
                columns, data = index_columns(constraint.columns, item_open)
                data["indexType"] = constraint.kind.to_s
                [:constraint, built("index", constraint.name&.value, columns, line, data)]
              when :check
                nested = constraint.expr.is_a?(Ast::Nested)
                data["expression"] = inside.call("CHECK", nested) || constraint.expr.to_s
                data["notValid"] = true if not_valid
                [:constraint, built("check", constraint.name&.value, [], line, data)]
              when :exclude
                data["expression"] = inside.call("EXCLUDE", false) || constraint.elements.join(", ")
                data["using"] = constraint.using.value.downcase(:ascii) if constraint.using
                if constraint.where
                  predicate = inside.call("WHERE", false)
                  data["where"] = predicate if predicate
                end
                deferrable(constraint.characteristics, data)
                [:constraint, built("exclusion", constraint.name&.value, [], line, data)]
              end
            end

            def built(kind, name, columns, line, data)
              Ddl::Constraint.new(kind:, name:, columns:, line:, data: Ddl.sorted(data))
            end

            def deferrable(characteristics, data)
              return unless characteristics&.deferrable == true

              data["deferrable"] = characteristics.initially == :deferred ? "deferred" : "immediate"
            end

            def foreign_key(table_name, key, columns, line, not_valid)
              data = {}
              data["notValid"] = true if not_valid
              deferrable(key.characteristics, data)
              Ddl::ForeignKey.new(name: key.name&.value, from: table_name, to: name(key.foreign_table), columns:,
                                  references: key.referred_columns.map(&:value), on_delete: key.on_delete,
                                  on_update: key.on_update, line:, data: Ddl.sorted(data))
            end

            # A key's or index's column by its name, and the collation it compares in, when it names one.
            def named_column(expr)
              case expr
              when Ast::Identifier then [expr.ident, nil]
              when Ast::Collate
                expr.expr.is_a?(Ast::Identifier) ? [expr.expr.ident, Ddl.joined(expr.collation)] : nil
              end
            end

            # A column's order, when it isn't ascending with the dialect's default for NULLs.
            def order(column)
              desc = column.order == "DESC"
              nulls = nulls_order(column.nulls_first)
              if nulls.nil? then desc ? "desc" : nil
              elsif desc then "DESC #{nulls}"
              else nulls
              end
            end

            def nulls_order(first)
              if first.nil? then nil
              elsif first then "NULLS FIRST"
              else "NULLS LAST"
              end
            end

            # A column list's columns, or its expression, with each column's `order`, `collation`, `opclass` and
            # `length`, by column. A column listed twice with collations is an expression too, as SQLite reads it.
            def index_columns(columns, open)
              names, data = key_columns(columns)
              if names && !(data.key?("collation") && repeats?(names))
                [names, data]
              else
                expression = (open && @tokens.inside(open, false)) || columns.map(&:to_s).join(", ")
                [[], {"expression" => expression}]
              end
            end

            def repeats?(names)
              ci = @dialect.case_insensitive_columns?
              names.each_with_index.any? { |name, at| names[...at].any? { |other| Ddl.same?(other, name, ci) } }
            end

            # A column list's columns, each as often as it's listed, with each column's options by column; nil when a
            # part of it names no column.
            def key_columns(columns)
              names = []
              by_column = {"order" => [], "collation" => [], "opclass" => [], "length" => []}
              columns.each do |column|
                found = named_column(column.expr)
                if found
                  ident, collation = found
                  name = ident.value
                  length = nil
                elsif @dialect.mysql? && column.expr.is_a?(Ast::Function)
                  length = prefix_length(column.expr)
                  return nil if length.nil?

                  name = Ddl.object(column.expr.name)
                  collation = nil
                else
                  return nil
                end
                by_column["order"] << [name, order(column)]
                by_column["collation"] << [name, collation]
                by_column["opclass"] << [name, column.operator_class && Ddl.object(column.operator_class)]
                by_column["length"] << [name, length]
                names << name
              end
              data = {}
              by_column.each do |key, values|
                map = by_column_map(values)
                data[key] = map unless map.empty?
              end
              [names, Ddl.sorted(data)]
            end

            # MySQL's prefix index's length: `name(20)`.
            def prefix_length(function)
              text = "(#{function.arguments})".gsub(/\A[()]+|[()]+\z/, "")
              text.match?(/\A[+-]?[0-9]+\z/) && text.to_i.bit_length < 64 ? text.to_i : nil
            end

            # Each column's option by its name: its value, or, for a column listed more than once, each occurrence's
            # (null where one has none). A column with none is left out.
            def by_column_map(values)
              ci = @dialect.case_insensitive_columns?
              grouped = []
              values.each do |(name, value)|
                group = grouped.find { |(other, _)| Ddl.same?(other, name, ci) }
                group ? group[1] << value : grouped << [name, [value]]
              end
              map = grouped.reject { |(_, found)| found.all?(&:nil?) }
                           .to_h { |(name, found)| [name, found.length == 1 ? found.first : found] }
              Ddl.sorted(map)
            end
          end
        end
      end
    end
  end
end
