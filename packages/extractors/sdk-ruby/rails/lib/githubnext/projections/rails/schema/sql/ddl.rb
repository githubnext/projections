# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # The schema so far, as `sql-ddl` keeps it: the tables, views, keys, indexes, foreign keys, enums and
          # extensions the statements applied declare, each with the line it was declared on, and the statements not
          # applied.
          module Ddl
            # A column's default: its expression and its text as the file writes it.
            Default = Data.define(:expr, :text)

            Column = Struct.new(:name, :line, :data_type, :nullable, :primary_key, :default, :identity, :generated,
                                :options, keyword_init: true)

            # A key, index or check: `primary-key`, `unique`, `index`, `check` or `exclusion`. `original` is the name
            # PostgreSQL gives a primary key declared without one; `standalone` marks PostgreSQL's unique index
            # `CREATE UNIQUE INDEX` made, rather than a constraint's.
            Constraint = Struct.new(:kind, :name, :columns, :line, :data, :original, :standalone, keyword_init: true) do
              def standalone_index? = kind == "index" || standalone == true
            end

            Table = Struct.new(:name, :line, :view, :columns, :constraints, :data, :settings, :case_insensitive,
                               keyword_init: true) do
              def same?(left, right) = Ddl.same?(left, right, case_insensitive)
              def column(name) = columns.find { |column| same?(column.name, name) }
              def primary_key = constraints.find { |constraint| constraint.kind == "primary-key" }
            end

            ForeignKey = Struct.new(:name, :from, :to, :columns, :references, :on_delete, :on_update, :line, :data,
                                    keyword_init: true)

            # An enum type or an extension.
            Named = Struct.new(:name, :line, :data, keyword_init: true)

            # The kinds of statement that define a table's shape, listed and counted before the others.
            TABLE_KINDS = ["CREATE TABLE", "ALTER TABLE"].freeze

            # The options of a key's or index's data that are by column, each keyed by its column's name.
            BY_COLUMN = %w[order collation opclass length].freeze

            module_function

            # Whether two names are the same, in any case when `case_insensitive`.
            def same?(left, right, case_insensitive)
              left == right ||
                (case_insensitive && left.bytesize == right.bytesize && left.upcase(:ascii) == right.upcase(:ascii))
            end

            # A name's schema, if it names one, and the rest: `audit.events` is `audit` and `events`; `"main.users"`
            # has none.
            def split(name) = Build.split(name)

            def unquoted(part)
              return part unless part.length >= 2 && part.start_with?('"') && part.end_with?('"')

              part[1...-1].gsub('""', '"')
            end

            def quoted(part)
              part.match?(/[."]/) ? "\"#{part.gsub('"', '""')}\"" : part
            end

            def qualify(schema, local) = schema ? "#{schema}.#{local}" : local

            # A table's, view's or index's name as the dialect reads it: without its default schema.
            def name(dialect, object)
              parts = object.parts
              if parts.length == 2 && default_schema?(dialect, parts.first)
                parts = [parts.last]
              end
              parts.map { |part| quoted(part.value) }.join(".")
            end

            def default_schema?(dialect, schema)
              default = dialect.default_schema
              return false unless default

              any_case = dialect.case_insensitive_tables? || schema.quote.nil?
              schema.value == default || (any_case && schema.value.upcase(:ascii) == default.upcase(:ascii))
            end

            # A type's name without PostgreSQL's default `public` schema or SQL Server's `dbo`.
            def unqualified(name)
              name.delete_prefix("public.").then { |rest| rest == name ? name.delete_prefix("dbo.") : rest }
            end

            # A name's identifiers, unquoted, joined by dots: `"pg_catalog"."C"` is `pg_catalog.C`.
            def joined(object) = object.parts.map(&:value).join(".")

            # A type's name, unquoted and without PostgreSQL's default `public` schema.
            def object(object) = unqualified(joined(object))

            # A map sorted by its keys, as `serde_json`'s map is.
            def sorted(hash) = hash.sort_by { |key, _| key.b }.to_h
          end
        end
      end
    end
  end
end
