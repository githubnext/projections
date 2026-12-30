# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # The schema a dump's statements declare, as the equivalent `db/schema.rb`'s declarations: its tables,
          # columns, keys, indexes, checks, foreign keys, enums, extensions and views, with their SQL types and
          # defaults as the Rails types and values schema.rb writes.
          class Converter
            def initialize(dialect, enums)
              @dialect = dialect
              @enums = enums
            end

            def table(table)
              data = table.data.except("withoutRowid", "strict")
              settings = table.settings.join(" ")
              data["options"] = settings unless settings.empty? || settings == "ENGINE=InnoDB"
              constraints = table.constraints.map do |constraint|
                name = constraint.kind == "primary-key" ? nil : constraint.name
                Constraint.new(kind: constraint.kind, name:, line: constraint.line, columns: constraint.columns,
                               data: Converter.rails_data(constraint.data, constraint.columns))
              end
              Table.new(name: table.name, line: table.line, view: table.view,
                        columns: table.columns.map { |column| column(column) }, constraints:, data: Ddl.sorted(data))
            end

            def column(column)
              rails_type, options = RailsTypes.rails_type(column.data_type, @dialect, @enums)
              options.merge!(column.options)
              if column.generated
                options["as"] = column.generated[:expression]
                options["stored"] = true if column.generated[:stored]
                options["virtual"] = true
              end
              if @dialect.postgres? && column.identity
                if rails_type == "integer" then rails_type = "serial"
                elsif rails_type == "bigint" && !column.primary_key then rails_type = "bigserial"
                end
              end
              array = options["array"] == true
              default = nil
              if column.default
                kind, value = RailsTypes.default(column.default.expr, column.default.text, rails_type, array)
                default = value if kind == :value
              end
              Column.new(name: column.name, line: column.line, rails_type:, nullable: column.nullable,
                         primary_key: column.primary_key, default:, options: Ddl.sorted(options))
            end

            # A referential action as schema.rb names it; `NO ACTION` and `SET DEFAULT` are its default, left out.
            ACTIONS = {"cascade" => "cascade", "set null" => "nullify", "restrict" => "restrict"}.freeze

            def self.foreign_key(key)
              data = {}
              # Rails names keys `fk_rails_<hash>` itself and leaves that name out of schema.rb.
              data["name"] = key.name if key.name && !key.name.start_with?("fk_rails_")
              [["onDelete", key.on_delete], ["onUpdate", key.on_update]].each do |option, action|
                rails = ACTIONS[action]
                data[option] = rails if rails
              end
              data.merge!(rails_data(key.data, key.columns))
              references = key.references.empty? ? ["id"] : key.references
              ForeignKey.new(from: key.from, to: key.to, columns: key.columns, references:, line: key.line,
                             data: Ddl.sorted(data))
            end

            # A constraint's data as schema.rb writes it: `validate: false` for `NOT VALID`, and each by-column option
            # concise.
            def self.rails_data(data, columns)
              data = data.dup
              data["validate"] = false unless data.delete("notValid").nil?
              %w[order opclass length].each do |key|
                values = data[key]
                data[key] = concise(values, columns) if values.is_a?(Hash)
              end
              Ddl.sorted(data)
            end

            # Rails' `concise_options`: one value for every column is that value alone.
            def self.concise(values, columns)
              first = values.values.first
              return values if values.empty? || values.length != columns.length

              values.values.all? { |value| value == first } ? first : values
            end
          end

          module_function

          # Rails' own rows: the migration versions in `schema_migrations`, whose latest is the schema's version;
          # `[read?, version]`.
          def insert(insert, version)
            case Ddl.object(insert.table)
            when "schema_migrations" then nil
            when "ar_internal_metadata" then return [true, version]
            else return [false, version]
            end
            return [false, version] if insert.rows.nil?

            versions = insert.rows.filter_map do |row|
              first = row.first
              next unless first.is_a?(Ast::Literal) && %i[string number].include?(first.value.kind)

              first.value.value
            end
            versions << version if version
            # Versions are timestamps: the longest, then the greatest, is the latest.
            [true, versions.max_by { |found| [found.length, found.b] }]
          end

          # What a dump writes around the schema: session settings, the sequences behind serial columns, locks and the
          # `DROP` before each `CREATE`.
          def boilerplate?(words)
            first, second, third = words
            %w[SET SELECT LOCK UNLOCK USE BEGIN COMMIT PRAGMA].include?(first) ||
              (%w[CREATE ALTER].include?(first) && second == "SEQUENCE") ||
              (first == "DROP" && %w[TABLE VIEW].include?(second)) ||
              (first == "COMMENT" && second == "ON" && %w[EXTENSION SCHEMA].include?(third))
          end

          # Reads the schema in the SQL `source`, from the file `path`.
          def read(source, path)
            dialect = Dialect.of_dump(source)
            statements = Script.parse_dump(source, path, dialect)
            applier = Applier.new(path, dialect)
            version = nil
            statements.each do |statement|
              next if boilerplate?(statement.words)

              read = if statement.ast.is_a?(Ast::Insert)
                       found, version = insert(statement.ast, version)
                       found
                     else
                       applier.apply(statement)
                     end
              applier.skip(statement) unless read
            end
            applier.finish
            converter = Converter.new(dialect, applier.enums.map(&:name))
            Dump.new(
              version:, limitations: [applier.unread].compact, skipped: applier.skipped,
              tables: applier.tables.map { |table| converter.table(table) },
              foreign_keys: applier.foreign_keys.map { |key| Converter.foreign_key(key) },
              enums: applier.enums.map { |item| Named.new(name: item.name, line: item.line, data: item.data) },
              extensions: applier.extensions.map { |item| Named.new(name: item.name, line: item.line, data: item.data) },
              dialect: dialect.name
            )
          end
        end
      end
    end
  end
end
