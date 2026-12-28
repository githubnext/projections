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

            def create_index(index)
              written = name(index.name)
              schema, local = Ddl.split(written)
              local = Ddl.unquoted(local)
              table_name = name(index.table_name)
              table_name = Ddl.qualify(schema, table_name) if @dialect.sqlite? && Ddl.split(table_name).first.nil?
              return true if excluded?(table_name)

              on = @tokens.find_keyword(0, @tokens.length, "ON") || 0
              open = @tokens.open(on, @tokens.length)
              columns, data = index_columns(index.columns, open)
              data["using"] = index.using.downcase(:ascii) if index.using && index.using != "BTREE"
              if index.predicate
                after = (open && @tokens.closing(open)) || 0
                at = @tokens.find_keyword(after, @tokens.length, "WHERE")
                data["where"] = @tokens.text(at + 1, @tokens.length - 1) if at
              end
              data["include"] = index.include.map(&:value) unless index.include.empty?
              data["nullsNotDistinct"] = true if index.nulls_distinct == false
              line = @tokens.line
              target = table(table_name)
              return false unless target

              table_name = target.name
              owner = @dialect.mysql? ? nil : Ddl.split(table_name).first
              existing = index_at(owner, local, @dialect.mysql? ? table_name : nil)
              return true if existing && index.if_not_exists

              if existing
                at, position = existing
                return true if @dialect.postgres? && !@tables[at].constraints[position].standalone_index?

                if @dialect.postgres?
                  @tables[at].constraints.delete_at(position)
                else
                  drop_constraint(@tables[at].name, @tables[at].constraints[position].name || "")
                end
              end
              target = table(table_name)
              return false unless target

              constraint = built(index.unique ? "unique" : "index", local, columns, line, data)
              constraint.standalone = true if @dialect.postgres? && index.unique
              target.constraints << constraint
              true
            end

            # The table and position of the index named `name` (`ix`, or `audit.ix` in another schema), on the table
            # `on` when given.
            def index_named(name, on)
              schema, local = Ddl.split(name)
              index_at(schema, Ddl.unquoted(local), on)
            end

            def index_at(schema, name, on)
              @tables.each_with_index do |table, at|
                candidate = if on then Ddl.same?(table.name, on, case_insensitive)
                            else in_schema?(table.name, schema)
                            end
                next unless candidate

                position = table.constraints.index do |constraint|
                  next false if constraint.kind == "check"

                  if @dialect.postgres?
                    drop_matches?(constraint, table.name, name, table.case_insensitive)
                  else
                    !constraint.name.nil? && table.same?(constraint.name, name)
                  end
                end
                return [at, position] if position
              end
              nil
            end

            def in_schema?(table_name, schema)
              own = Ddl.split(table_name).first
              return own.nil? if schema.nil?

              !own.nil? && Ddl.same?(own, schema, case_insensitive)
            end

            # PostgreSQL names a primary key declared without a name `<table>_pkey`.
            def drop_matches?(constraint, table_name, name, case_insensitive)
              stored = constraint.name || constraint.original
              return Ddl.same?(stored, name, case_insensitive) if stored

              constraint.kind == "primary-key" && name == "#{Ddl.unquoted(Ddl.split(table_name).last)}_pkey"
            end

            # Drops the constraint, index or foreign key of `table_name` named `name`.
            def drop_constraint(table_name, name)
              at = find(table_name)
              return unless at

              target = @tables[at]
              owner = target.name
              ci = target.case_insensitive
              named = ->(found) { !found.nil? && Ddl.same?(found, name, ci) }
              @foreign_keys.reject! { |key| Ddl.same?(key.from, owner, case_insensitive) && named.call(key.name) }
              postgres = @dialect.postgres?
              target.constraints.select! do |constraint|
                (postgres && constraint.standalone_index?) || !drop_matches?(constraint, owner, name, ci)
              end
              return if target.primary_key

              target.columns.each { |column| column.primary_key = false }
            end

            # PostgreSQL names a primary key declared without a name when it's declared: `<table>_pkey`, or, when that
            # name is taken, with a number after it.
            def name_created_primary(table)
              return unless @dialect.postgres?

              key = table.constraints.find { |constraint| constraint.kind == "primary-key" && constraint.name.nil? }
              return unless key

              checks = table.constraints.select { |constraint| constraint.kind == "check" }.filter_map(&:name)
              name_primary(table.name, key, checks)
            end

            def name_primary(table_name, key, pending_checks)
              return if !@dialect.postgres? || key.name

              schema, local = Ddl.split(table_name)
              base = "#{Ddl.unquoted(local)}_pkey"
              name = base
              suffix = 0
              while pending_checks.include?(name) || occupied?(schema, name)
                suffix += 1
                name = "#{base}#{suffix}"
              end
              key.original = name
            end

            def occupied?(schema, name)
              relation = Ddl.qualify(schema, Ddl.quoted(name))
              @tables.any? do |table|
                table.name == relation ||
                  (Ddl.split(table.name).first == schema &&
                   table.constraints.any? { |constraint| drop_matches?(constraint, table.name, name, false) })
              end || @foreign_keys.any? { |key| Ddl.split(key.from).first == schema && key.name == name }
            end

            def drop_table(name)
              at = find(name)
              return unless at

              dropped = @tables.delete_at(at).name
              sqlite = @dialect.sqlite?
              @foreign_keys.reject! do |key|
                Ddl.same?(key.from, dropped, case_insensitive) || (!sqlite && Ddl.same?(key.to, dropped, case_insensitive))
              end
            end

            def create_view(view)
              at = @tokens.find_keyword(0, @tokens.length, "AS")
              return false unless at

              finish = @tokens.length
              finish -= 1 while finish > at + 1 && (@tokens.keyword?(finish - 1, "DATA") || @tokens.keyword?(finish - 1, "NO"))
              finish = finish < @tokens.length && @tokens.keyword?(finish - 1, "WITH") ? finish - 1 : @tokens.length
              definition = @tokens.text(at + 1, finish - 1).gsub(/\A\p{White_Space}+|\p{White_Space}+\z/, "")
              data = {"definition" => definition}
              data["materialized"] = true if view.materialized
              view_name = name(view.name)
              if find(view_name)
                return true if view.if_not_exists

                drop_table(view_name)
              end
              @tables << Ddl::Table.new(name: view_name, line: @tokens.line, view: true, columns: [], constraints: [],
                                        data: Ddl.sorted(data), settings: [], case_insensitive: false)
              true
            end

            def create_enum(create)
              enum_name = Ddl.object(create.name)
              @enums.reject! { |item| item.name == enum_name }
              data = {"values" => create.labels}
              namespace = enum_namespace(create.name)
              data["namespace"] = namespace if namespace
              @enums << Ddl::Named.new(name: enum_name, line: @tokens.line, data: Ddl.sorted(data))
              true
            end

            # The namespace (schema) an enum type's name puts it in, from its identifiers: none for an unqualified
            # name, or one in PostgreSQL's `public` or SQL Server's `dbo`.
            def enum_namespace(object)
              parts = object.parts.map(&:value)
              schema = parts[...-1]
              case schema.length
              when 0 then nil
              when 1 then %w[public dbo].include?(schema.first) ? nil : schema.first
              else schema.map { |part| Ddl.quoted(part) }.join(".")
              end
            end

            def create_extension(extension)
              unless @extensions.any? { |item| item.name == extension.name }
                @extensions << Ddl::Named.new(name: extension.name, line: @tokens.line, data: {})
              end
              true
            end

            def comment(comment)
              case comment.object_type
              when "TABLE", "VIEW", "MATERIALIZED VIEW"
                table_name = name(comment.object_name)
                return true if excluded?(table_name)

                target = table(table_name)
                return false unless target

                target.data = Ddl.sorted(target.data.merge("comment" => comment.comment))
              when "COLUMN" then return comment_column(comment)
              when "INDEX"
                found = index_named(name(comment.object_name), nil)
                return false unless found

                constraint = @tables[found[0]].constraints[found[1]]
                constraint.data = Ddl.sorted(constraint.data.merge("comment" => comment.comment))
              end
              true
            end

            def comment_column(comment)
              *table_parts, column_name = comment.object_name.parts
              return false if column_name.nil?

              table_name = name(Ast::ObjectName.new(parts: table_parts))
              return true if excluded?(table_name)

              column = table(table_name)&.column(column_name.value)
              return false unless column

              column.options = Ddl.sorted(column.options.merge("comment" => comment.comment))
              true
            end
          end
        end
      end
    end
  end
end
