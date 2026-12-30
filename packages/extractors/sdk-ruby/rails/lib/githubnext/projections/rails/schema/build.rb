# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # One schema file as `Build` draws it: its path, the database it describes (`""` for the primary database's
        # `db/schema.rb`, otherwise its name: `db/queue_schema.rb` is `queue`), and its `Dump`.
        Source = Data.define(:path, :database, :dump)

        # The `database/v0` entities and relationships of read schemas.
        class Build
          # The kind each item's evidence names.
          EVIDENCE = "rails-schema"

          # The schema a name is in, when it names one: `billing.invoices` is in `billing`, `"my.schema".invoices` in
          # `my.schema`, and a catalog's `sales.billing.invoices` in `sales.billing`.
          def self.namespace(name)
            schema, = split(name)
            return nil unless schema

            parent, part = split(schema)
            parent.nil? ? unquoted(part) : schema
          end

          # A name's schema, if it names one, and the rest: `audit.events` is `audit` and `events`; `"main.users"` has
          # none.
          def self.split(name)
            quoted = false
            last = nil
            name.each_char.with_index do |character, index|
              quoted = !quoted if character == '"'
              last = index if character == "." && !quoted
            end
            last ? [name[...last], name[(last + 1)..]] : [nil, name]
          end

          # A part of a name without the double quotes that keep a dot in it.
          def self.unquoted(part)
            return part unless part.length >= 2 && part.start_with?('"') && part.end_with?('"')

            part[1...-1].gsub('""', '"')
          end

          attr_reader :entities, :relationships

          def initialize
            @entities = []
            @relationships = []
            @ids = {}
          end

          # Draws every source's enums, tables and views with their columns, keys and indexes, then their foreign keys;
          # answers the entities and relationships.
          def draw(sources)
            sources.each do |source|
              named = source.database.empty? ? nil : source.database
              source.dump.enums.each do |item|
                data = item.data.merge("database" => named)
                namespace(data, item.name)
                entity("enum", enum_id(source.database, item.name), item.name, data, source.path, item.line)
              end
              source.dump.tables.each { |table| table(source, table, named) }
              source.dump.foreign_keys.each { |key| foreign_key(source, key) }
            end
            [@entities, @relationships]
          end

          # The type a column shows: its Rails type with its size (`string(100)`, `decimal(10,2)`, `datetime(6)`), a
          # PostgreSQL enum's name, and `[]` for an array.
          def self.shown_type(column)
            options = column.options
            enum = options["enum_type"]
            base = enum.is_a?(String) ? enum : column.rails_type
            args = if options.key?("limit") && !options["limit"].nil? then [argument(options["limit"])]
                   elsif options.key?("precision") && !options["precision"].nil?
                     [options["precision"], options["scale"]].compact.map { |value| argument(value) }
                   else []
                   end
            shown = args.empty? ? base.dup : "#{base}(#{args.join(',')})"
            shown << "[]" if options["array"] == true
            shown
          end

          def self.argument(value)
            value.is_a?(String) ? value : Text.stable(value)
          end

          private

          def table(source, table, named)
            table_id = table_id(source.database, table.name, table.view)
            data = table.data.merge("database" => named)
            namespace(data, table.name)
            entity(table.view ? "view" : "table", table_id, table.name, data, source.path, table.line)
            table.columns.each { |column| column(source, table_id, column) }
            table.constraints.each { |item| constraint(source, table, table_id, item) }
          end

          def claim(identity, path, line)
            if @ids.key?(identity)
              Projections.fail(
                "A schema file declares the same table, column, index or constraint twice: fix the schema, or dump it again",
                Diagnostic.new(message: "declares #{identity} more than once", path:, line:)
              )
            end
            @ids[identity] = true
          end

          def evidence(path, line)
            [{"kind" => EVIDENCE, "source" => path, "location" => {"line" => line}}]
          end

          def entity(kind, identity, label, data, path, line)
            claim(identity, path, line)
            @entities << {"id" => identity, "kind" => kind, "label" => label, "data" => data, "confidence" => "authoritative",
                          "evidence" => evidence(path, line)}
            identity
          end

          def relationship(kind, from, to, discriminator, path, line)
            identity = Text.id(kind, [from, to, discriminator])
            claim(identity, path, line)
            @relationships << {"id" => identity, "kind" => kind, "from" => from, "to" => to, "confidence" => "authoritative",
                               "evidence" => evidence(path, line)}
          end

          def table_id(database, name, view)
            Text.id(view ? "view" : "table", [database, name])
          end

          def enum_id(database, name)
            database.empty? ? Text.id("enum", [name]) : Text.id("enum", [database, name])
          end

          # Adds the schema an enum's, table's or view's `name` is in, when it names one, as `namespace`: with several
          # PostgreSQL schemas, Rails writes `create_table "billing.invoices"`. An enum a `structure.sql` declares
          # already has it, from its identifiers as written.
          def namespace(data, name)
            return if data.key?("namespace")

            namespace = Build.namespace(name)
            data["namespace"] = namespace if namespace
          end

          def column(source, table_id, column)
            data = {
              "table" => table_id, "type" => Build.shown_type(column), "railsType" => column.rails_type,
              "nullable" => column.nullable, "primaryKey" => column.primary_key, "hasDefault" => !column.default.nil?,
              "default" => column.default
            }
            data.merge!(column.options)
            identity = entity("column", Text.id("column", [table_id, column.name]), column.name, data, source.path, column.line)
            relationship("contains", table_id, identity, "", source.path, column.line)
            enum = column.options["enum_type"]
            return unless enum.is_a?(String)

            target = enum_id(source.database, enum)
            relationship("enum-type", identity, target, "", source.path, column.line) if @ids.key?(target)
          end

          def constraint(source, table, table_id, item)
            expression = item.data["expression"]
            expression = nil unless expression.is_a?(String)
            discriminator = item.name || expression || Text.stable(item.columns)
            identity = Text.id("constraint", [table_id, item.kind, discriminator])
            label = item.name || if expression && item.columns.empty?
                                   "#{item.kind} (#{expression})"
                                 else
                                   "#{item.kind} (#{item.columns.join(', ')})"
                                 end
            data = {"table" => table_id, "type" => item.kind, "columns" => item.columns, "databaseName" => item.name}
            data.merge!(item.data)
            constraint = entity("constraint", identity, label, data, source.path, item.line)
            relationship("contains", table_id, constraint, "", source.path, item.line)
            item.columns.each do |name|
              next unless table.columns.any? { |column| column.name == name }

              relationship("constrains", constraint, Text.id("column", [table_id, name]), "", source.path, item.line)
            end
          end

          def foreign_key(source, key)
            tables = source.dump.tables
            from = tables.find { |table| table.name == key.from }
            target = tables.find { |table| table.name == key.to }
            unless from
              Projections.fail(
                "A schema file adds a foreign key to a table it doesn't create: fix the schema, or dump it again",
                Diagnostic.new(message: "adds a foreign key to #{key.from}, which the schema doesn't create", path: source.path,
                               line: key.line)
              )
            end
            from_id = table_id(source.database, from.name, from.view)
            to_id = table_id(source.database, key.to, false)
            identity = Text.id("constraint", [from_id, "foreign-key", Text.stable(key.columns), to_id])
            data = {"table" => from_id, "type" => "foreign-key", "columns" => key.columns, "target" => to_id,
                    "references" => key.references}
            data.merge!(key.data)
            constraint = entity("constraint", identity, "foreign-key (#{key.columns.join(', ')})", data, source.path, key.line)
            relationship("contains", from_id, constraint, "", source.path, key.line)
            # A key to a table in another database or schema file links to nothing here.
            references(source, key, from, target, from_id, to_id, constraint) if target
          end

          def references(source, key, from, target, from_id, to_id, constraint)
            relationship("references", constraint, to_id, "", source.path, key.line)
            has = ->(table, name) { table.columns.any? { |column| column.name == name } }
            key.columns.zip(key.references).each do |column, reference|
              break if reference.nil?
              next unless has.call(from, column)

              column_id = Text.id("column", [from_id, column])
              relationship("constrains", constraint, column_id, "", source.path, key.line)
              next unless has.call(target, reference)

              relationship("foreign-key", column_id, Text.id("column", [to_id, reference]), constraint, source.path, key.line)
            end
          end
        end
      end
    end
  end
end
