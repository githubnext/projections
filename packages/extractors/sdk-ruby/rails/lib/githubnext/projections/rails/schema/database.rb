# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # What the reader always leaves out, listed in `metadata.limitations`.
        LIMITATIONS = [
          "The schema db/schema.rb or db/structure.sql declares, not a live database or the migrations that produced " \
          "it; no Ruby, gem or database is involved.",
          "Column types are Rails types with their limit, precision and scale, not the adapter's SQL types; " \
          "db/structure.sql's SQL types are mapped to the Rails types schema.rb would show.",
          "Statements other than Active Record's schema declarations (execute, plugin statements, conditionals; in " \
          "db/structure.sql, functions, triggers and other SQL) are listed in metadata.skipped, not interpreted.",
          "Default foreign-key columns follow ActiveSupport's inflections plus the irregular, uncountable, plural and " \
          "singular rules the inflections initializer declares.",
          "When an application has both db/schema.rb and db/structure.sql, an unconditional " \
          "config.active_record.schema_format in config/application.rb chooses one; otherwise db/schema.rb is read."
        ].freeze

        # The limitations of reading db/structure.sql, listed when one is read.
        SQL_LIMITATIONS = [
          "db/structure.sql is read with sqlparser in the PostgreSQL, MySQL or SQLite dialect its dump tool's output " \
          "shows, one statement at a time.",
          "db/structure.sql's expressions (defaults, checks, index expressions and predicates) are kept as the dump " \
          "writes them, which can differ in parentheses and casts from schema.rb's."
        ].freeze

        # What stages share: the request for the revision they read, its schema files (each a path and its source)
        # and inflections (and the initializer they were read from), the schemas read (each file's `Dump`, in the order
        # of `sources`), the entities and relationships drawn, and more metadata of the extraction, beside its
        # framework, sources, versions, extensions, skipped statements and limitations.
        class Database
          attr_reader :request
          attr_accessor :sources, :inflections, :inflections_path, :schemas, :entities, :relationships, :metadata

          def initialize(request)
            @request = request
            @sources = []
            @inflections = Inflections.new
            @inflections_path = nil
            @schemas = []
            @entities = []
            @relationships = []
            @metadata = {}
            @missing = {}
          end

          # The files stage: the schema files `schemas` names, or the one application's own, and the inflections its
          # initializer (or the one `inflections` names) declares, each checked as its input is.
          def read_files(schemas, inflections)
            Inputs.check_schemas(schemas) if schemas
            Inputs.check_inflections(inflections) if inflections
            files = @request.files
            paths = schema_files(files, schemas)
            @inflections, @inflections_path = read_inflections(files, paths, inflections)
            @inflections.unread.each { |rule| Projections.log("Inflection rule not read: #{rule}") }
            @sources = paths.map do |file|
              [file, read_source(file, "A schema file can't be read: save it as UTF-8, at most 32 MiB, or dump the schema again")]
            end
            self
          end

          # The schemas stage: each schema file's declarations, `db/schema.rb`'s read with `dsl`.
          def read_schemas(dsl)
            @sources.each { |path, source| @schemas << Schema.read_schema(path, source, @inflections, dsl) }
            self
          rescue Inflections::TooSlowError => error
            # Failed, rather than names another rule gives in its place, which a faster machine wouldn't publish.
            Projections.fail("An inflection rule takes too long to match a table's name: simplify it, or name another " \
                             "initializer with inputs.inflections", {"message" => error.message, "path" => @inflections_path})
          end

          # The entities stage: each table and view, its columns, keys and indexes, the foreign keys between them, and
          # the enums.
          def draw
            entities, relationships = Build.new.draw(Schema.sources(@sources, @schemas))
            @entities.concat(entities)
            @relationships.concat(relationships)
            self
          end

          # The extraction, with a diagnostic for each statement it skipped, before the SDK writes it: its items in
          # the order they were drawn.
          def extraction
            extraction = Schema.assemble(@sources, @schemas, @entities, @relationships, @metadata)
            extraction["metadata"]["skipped"].each do |skipped|
              Projections.log("#{skipped['source']}:#{skipped['line']}: not a schema declaration Projections reads: " \
                              "#{skipped['text']}")
            end
            extraction["metadata"]["inflections"] = @inflections_path if @inflections_path
            extraction["missingInputs"] = @missing.keys.sort unless @missing.empty?
            Schema.database_extraction(extraction)
          end

          # Whether the declared input `path` (a file or folder an input names) exists at the examined revision, read
          # across it with `Request#exists?` (it may leave the project, never the repository, nor go through a link or
          # out of a declared scope); one that doesn't is a missing input. One it can't check is neither, as the Rust
          # built-in had it: not read, and not missing.
          def input_exists?(path)
            exists = @request.exists?(path)
            missing_input(path) unless exists
            exists
          rescue ArgumentError, ExtractorInputError
            false
          end

          # Records a declared input the examined revision lacks.
          def missing_input(path)
            anchor = path.sub(%r{\A(?:\./)+}, "")
            # Its trailing `/`s, by a scan rather than a pattern, which would retry each run of them from every position.
            ending = anchor.length
            ending -= 1 while ending.positive? && anchor[ending - 1] == "/"
            @missing[anchor[0, ending]] = true
          end

          private

          # Fails, as an invalid `inputs.inflections` does, when `path` holds a `\`: a declared path separates its
          # folders with `/` alone. One out of the repository is left to `input_exists?`, which neither reads it nor
          # records it missing.
          def declared_inflections(path)
            @request.declared_path(path)
          rescue ExtractorInputError
            nil
          rescue ArgumentError => error
            Inputs.invalid_inflections(error)
          end

          def read_source(path, summary)
            @request.read_text(path)
          rescue StandardError => error
            Projections.fail(summary, Diagnostic.new(message: error.message, path:))
          end

          # The anchor checks of the subject, failing as the built-in does on an anchor that isn't one.
          def anchored
            yield
          rescue ArgumentError, TypeError => error
            Projections.fail(error.message)
          end

          # The schema files to read: those `selected` names, or the one application's own.
          def schema_files(files, selected)
            return selected_files(selected) if selected

            found = files.reject { |file| Files.ignored?(file) }.select { |file| Files.schema_file(file) }
            # A revision without any (before the application was added) has no tables. Schema files only ignored
            # folders hold aren't the application's, so the subject is absent then too: each discovery glob is a missing
            # anchor, as one that matches none of the files found is, within a declared scope too.
            anchored do
              if found.empty?
                Files::DISCOVERED.each { |pattern| @request.subject_found(pattern, false) }
              else
                @request.subject_matches_any?(Files::DISCOVERED)
              end
            end
            roots = found.map { |file| Files.schema_file(file).first }.uniq.sort
            if roots.length > 1
              schemas = roots.map { |root| found.include?("#{root}db/schema.rb") ? "#{root}db/schema.rb" : "#{root}db/structure.sql" }
              Projections.fail("The repository has more than one Rails application: select one's schema with inputs.schema",
                               "The applications' schemas are #{schemas.join(', ')}")
            end
            kept(files, found)
          end

          def selected_files(selected)
            Inputs.check_schemas(selected)
            selected.select do |file|
              # A revision before the schema existed has no tables; a declared one the revision lacks is a missing
              # input even when another is there.
              exists = anchored { subject_path?(file) }
              missing_input(file) unless exists
              exists
            end
          end

          # Whether the subject's anchor `path`, a path an input names, exists, read lexically as the Rust SDK reads one
          # (`db/./schema.rb` is `db/schema.rb`), and recorded as the input names it.
          def subject_path?(path)
            Schema.subject_path?(@request, path)
          end

          # Of the schema files found, the ones the application keeps: for a database with both `schema.rb` and
          # `structure.sql`, the format `config/application.rb` sets, otherwise `schema.rb`.
          def kept(files, found)
            found.select do |file|
              root, database = Files.schema_file(file)
              other = found.find do |candidate|
                candidate != file && Files.schema_file(candidate) == [root, database] && Files.sql?(candidate) != Files.sql?(file)
              end
              next true unless other

              Files.sql?(file) == application_sql?(files, root)
            end
          end

          def application_sql?(files, root)
            application = "#{root}config/application.rb"
            return false unless files.include?(application)

            source = read_source(application, "An application's config/application.rb can't be read: save it as UTF-8, " \
                                              "at most 32 MiB, or name the schema files to read with inputs.schemas")
            Files.sql_format(source) || false
          end

          # The inflections a schema file's application declares, if its initializer exists: the one `named` names,
          # else the first schema's application's own; and the initializer's path.
          def read_inflections(files, schemas, named)
            inflections = Inflections.new
            path = if named
                     Inputs.check_inflections(named)
                     declared_inflections(named)
                     named
                   else
                     root = schemas.first && Files.schema_file(schemas.first)&.first
                     candidate = root && "#{root}config/initializers/inflections.rb"
                     candidate if candidate && files.include?(candidate)
                   end
            return [inflections, nil] unless path && input_exists?(path)

            source = read_source(path, "The inflections initializer can't be read: save it as UTF-8, at most 32 MiB, or " \
                                       "name another with inputs.inflections")
            statements = Schema.unparsed("The inflections initializer doesn't parse as Ruby: fix it, or report it if Ruby runs it") do
              Ruby.parse(source, path)
            end
            [inflections.read(statements), path]
          end
        end
      end
    end
  end
end
