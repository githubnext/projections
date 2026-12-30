# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # A column: its name, the line it is declared on, its Rails type (the `t.<type>` method, `t.column`'s type or a
        # virtual column's `type:`), whether it is nullable or in the primary key, its default (a JSON value, nil for
        # none) and its other options (`limit`, `precision`, `scale`, `array`, ...), by name.
        Column = Struct.new(:name, :line, :rails_type, :nullable, :primary_key, :default, :options, keyword_init: true) do
          def initialize(name:, line:, rails_type:, nullable: true, primary_key: false, default: nil, options: {})
            super
          end
        end

        # A key, index or check: its kind (`primary-key`, `index`, `unique`, `check` or `exclusion`), its name (or nil),
        # its columns, its line and its data (`expression`, `where`, `using`, ...).
        Constraint = Struct.new(:kind, :name, :columns, :line, :data, keyword_init: true) do
          def initialize(kind:, line:, name: nil, columns: [], data: {})
            super
          end
        end

        # A table or a view: its name, its line, whether it is a view, its columns and constraints, and its data
        # (`comment`, `options`, a view's `definition`, ...).
        Table = Struct.new(:name, :line, :view, :columns, :constraints, :data, keyword_init: true) do
          def initialize(name:, line:, view: false, columns: [], constraints: [], data: {})
            super
          end
        end

        # A foreign key from the `columns` of the table `from` to the `references` of the table `to`, declared on
        # `line`, with its data (`name`, `onDelete`, `onUpdate`, `validate`, `deferrable`, ...).
        ForeignKey = Struct.new(:from, :to, :columns, :references, :line, :data, keyword_init: true) do
          def initialize(from:, to:, columns:, references:, line:, data: {})
            super
          end
        end

        # An enum type or an extension: its name, line and data (an enum's `values`).
        Named = Struct.new(:name, :line, :data, keyword_init: true) do
          def initialize(name:, line:, data: {})
            super
          end
        end

        # One schema file's declarations, as Rails dumps them: `ActiveRecord::Schema[7.1]`'s format (`7.1`, which
        # decides defaults the file leaves out), the `define(version:)` migration version, its tables, foreign keys,
        # enums and extensions, the statements it doesn't read (each a line and the text of that line), a
        # `db/structure.sql`'s database (`postgresql`, `mysql` or `sqlite`) and what reading it left out, in words.
        Dump = Struct.new(:format, :version, :tables, :foreign_keys, :enums, :extensions, :skipped, :dialect,
                          :limitations, keyword_init: true) do
          def initialize(format: nil, version: nil, tables: [], foreign_keys: [], enums: [], extensions: [], skipped: [],
                         dialect: nil, limitations: [])
            super
          end

          # Whether its format makes `datetime` columns default to precision 6 (Rails 7.0 and later).
          def precise_datetimes?
            major = format&.split(".")&.first
            !major.nil? && major.match?(/\A\d+\z/) && major.to_i >= 7
          end

          # The table it declares named `name`, to change, or nil.
          def table(name)
            tables.find { |table| table.name == name }
          end

          # Lists the statement at `line`, by the first line of its `text`, in `metadata.skipped`: one it doesn't read.
          def skip(line, text)
            skipped << [line, text.lines.first.to_s.chomp.strip]
            self
          end
        end
      end
    end
  end
end
