# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # CREATE INDEX, and the names PostgreSQL gives the keys and indexes it creates.
          class Applier
            private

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
          end
        end
      end
    end
  end
end
