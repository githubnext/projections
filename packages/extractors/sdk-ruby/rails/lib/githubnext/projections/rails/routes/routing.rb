# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # What stages share: the request for the revision they read, each application's routes file (`files`, by
        # `STAGE_FILES`: `RoutesFile`s), what each evaluates to (`evaluated`, in the same order, by `STAGE_EVALUATE`:
        # `Evaluated`), the extraction's `entities` (by `STAGE_ENTITIES`) and more `metadata` of the extraction, beside
        # its framework, applications, unresolved count and limitations.
        class Routing
          attr_reader :request
          attr_accessor :files, :evaluated, :entities, :metadata

          def initialize(request)
            @request = request
            @files = []
            @evaluated = []
            @entities = []
            @metadata = {}
            @missing = {}
          end

          # The revision's file `path`, nil when it doesn't have it; one that can't be read fails as a routes file
          # another draws does.
          def read(path)
            read_or_fail(path, "A routes file can't be read: save it as UTF-8, at most 32 MiB")
          end

          # The files stage: each application's routes file (those `routes` selects that the revision has, or every
          # application's), its inflections (from `inflections`, or the initializer beside it) and whether it is
          # API-only, each checked as its input is before anything is read.
          def read_files(routes, inflections)
            Inputs.check_routes(routes) unless routes.nil?
            Inputs.check_inflections(inflections)
            declared_inflections(inflections) unless inflections.nil?
            @inflections_input = inflections
            routes_files(routes).each do |path|
              root = Routes.application_root(path) || ""
              read = read_inflections(root, inflections)
              application = read_or_fail("#{root}config/application.rb",
                                         "An application's config/application.rb can't be read: save it as UTF-8, at most 32 MiB")
              api_only = application ? Routes.api_only?(application) : false
              source = Routes.failing("A routes file can't be read: save it as UTF-8, at most 32 MiB, or name the routes " \
                                      "files to read with inputs.routes", path) { @request.read_text(path) }
              @files << RoutesFile.new(root:, path:, source:, api_only:, inflections: read)
            end
            self
          end

          # The evaluate stage: each routes file evaluated with the routing `dsl` (Rails' own, `Dsl.rails`, or a team's),
          # reading the files it draws from the revision.
          def evaluate(dsl)
            read = method(:read)
            @evaluated = @files.map do |file|
              application = Application.new(root: file.root, path: file.path, source: file.source, api_only: file.api_only,
                                            inflections: file.inflections, read:)
              Routes.evaluated(application, dsl)
            rescue Inflections::TooSlowError => error
              # Failed, rather than names another rule gives in its place, which a faster machine wouldn't publish.
              Projections.fail("An inflection rule takes too long to match a resource's name: simplify it, or name " \
                               "another initializer with inputs.inflections",
                               {"message" => error.message,
                                "path" => @inflections_input || "#{file.root}config/initializers/inflections.rb"})
            end
            self
          end

          # The entities stage: each application's constrained scopes, routes and unresolved declarations, for each
          # routes file evaluated (none without the evaluate stage).
          def draw
            @files.take(@evaluated.length).zip(@evaluated).each do |file, evaluated|
              # The application's directory names its IDs without trailing slashes (`web` for `web//config/routes.rb`).
              @entities.concat(Routes.route_entities(file.root.sub(%r{/+\z}, ""), evaluated))
            end
            self
          end

          # The extraction: the entities, and metadata naming the framework, each application, how many declarations
          # weren't expanded (with a diagnostic when any weren't) and the limitations, before the SDK writes it.
          def extraction
            unresolved = @evaluated.sum { |evaluated| evaluated.unresolved.length }
            if unresolved.positive?
              Projections.log("#{unresolved} routing declarations weren't expanded; they are listed as unresolved entities")
            end
            metadata = @metadata.merge(
              "framework" => "rails", "authority" => "Rails config/routes.rb, evaluated statically by Projections",
              "applications" => @files.map { |file| {"routes" => file.path, "apiOnly" => file.api_only} },
              "unresolved" => unresolved, "limitations" => LIMITATIONS
            )
            extraction = {"protocolVersion" => 0, "schema" => API_SCHEMA, "entities" => @entities, "relationships" => [],
                          "metadata" => metadata}
            extraction["missingInputs"] = @missing.keys.sort unless @missing.empty?
            extraction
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
          # folders with `/` alone. One out of the repository is left to the read, which finds no such file.
          def declared_inflections(path)
            @request.declared_path(path)
          rescue ExtractorInputError
            nil
          rescue ArgumentError => error
            Inputs.invalid_inflections(error)
          end

          # The revision's file `path`, nil when it doesn't have it, failing with `summary` when it can't be read.
          def read_or_fail(path, summary)
            return nil unless listed.key?(path)

            Routes.failing(summary, path) { @request.read_text(path) }
          end

          # The routes files to read: those `routes` selects that the revision has, or every application's.
          def routes_files(routes)
            return discovered if routes.nil?

            routes.select do |path|
              # A revision before the routes file existed has no routes; a declared one the revision lacks is a missing
              # input even when another is there.
              exists = anchored { declared?(path) }
              missing_input(path) unless exists
              exists
            end
          end

          # Whether the declared routes file `path` exists, an anchor of the subject, as the Rust built-in checked one:
          # where its path leads, read lexically (it may leave the project, never the repository) and never through a
          # link, within the declared scope; it is recorded, and read and identified, as written. One that holds a `\`
          # raises `ArgumentError` saying to use `/`, as every declared path does.
          def declared?(path)
            begin
              @request.declared_path(path)
            rescue ExtractorInputError => error
              # Not an anchor at all: the SDK says why, in the words every SDK says it in. One its anchor rules let
              # through (a drive on Windows, a NUL) is still no path the extractor may read: it fails, as Rust's did.
              @request.subject_exists?(path)
              raise error
            end
            exists = @request.exists?(path)
            @request.subject_found(path, exists)
            exists
          end

          # Every application's routes file, outside ignored folders. The subject is the glob they're discovered with
          # (`DISCOVERED`), matched against them alone, as the Rust built-in matched it: a revision without any (before
          # the application was added) has no routes, and routes files only ignored folders hold (an engine's dummy app)
          # aren't an application's, so the subject is absent then too, whatever scope is declared.
          def discovered
            found = listed.keys.select { |file| !Routes.ignored?(file) && Routes.application_root(file) }
            @request.subject_found(DISCOVERED, !found.empty?)
            found
          end

          # The revision's files, each a key, listed once.
          def listed
            @listed ||= @request.files.to_h { |file| [file, true] }
          end

          # The anchor checks of the subject, failing as the built-in does on an anchor that isn't one.
          def anchored
            yield
          rescue ArgumentError, TypeError, ExtractorInputError => error
            Projections.fail(error.message)
          end

          # The inflections of the application at `root`: those its initializer (`initializer`, default
          # `config/initializers/inflections.rb`) declares, with a diagnostic for each rule it doesn't read.
          def read_inflections(root, initializer)
            inflections = Inflections.new
            path = initializer || "#{root}config/initializers/inflections.rb"
            source = read_or_fail(path, "The inflections initializer can't be read: save it as UTF-8, at most 32 MiB, or " \
                                        "name another with inputs.inflections")
            return inflections unless source

            statements = Routes.unparsed("The inflections initializer doesn't parse as Ruby: fix it, or report it if Ruby runs it") do
              Ruby.parse(source, path)
            end
            inflections.read(statements)
            inflections.unread.each { |rule| Projections.log("#{path}: inflection rule not read: #{rule}") }
            inflections
          end
        end
      end
    end
  end
end
