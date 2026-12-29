# frozen_string_literal: true

require "githubnext/projections"
require_relative "inflections"
require_relative "ruby"
require_relative "routes/text"
require_relative "routes/paths"
require_relative "routes/model"
require_relative "routes/keywords"
require_relative "routes/resource"
require_relative "routes/frame"
require_relative "routes/dsl"
require_relative "routes/mapper"
require_relative "routes/mapper/applied"
require_relative "routes/mapper/matching"
require_relative "routes/mapper/mount"
require_relative "routes/mapper/resources"
require_relative "routes/build"
require_relative "routes/options"
require_relative "routes/routing"

module GitHubNext
  module Projections
    module Rails
      # The core of the `rails-routes` built-in, public so a team composes its own routing conventions on top of it
      # rather than fork it: the route table a Rails application's `config/routes.rb` declares, read with Ruby's own
      # parser and never run, without booting the application, as `api/v0`.
      #
      # The routing DSL is evaluated as ActionDispatch's `Mapper` evaluates it, so resources, namespaces, scopes,
      # shallow nesting, concerns and `draw` expand to the routes, names and controllers `bin/rails routes` prints.
      # Anything that needs the running application (routes added by gems, computed arguments, loops) is listed as
      # unresolved rather than guessed.
      #
      # The built-in is `defaults`, a composition of named stages over a `Routing`, each made by its factory, the
      # definition's inputs read once into `Options` (`Routes.options`): `files` (`STAGE_FILES`) finds each
      # application's routes file, `evaluate` (`STAGE_EVALUATE`) evaluates it with the routing `Dsl` it's given and
      # `entities` (`STAGE_ENTITIES`) draws its routes. A team's routing helpers are methods of its own in that DSL
      # (`Dsl#define`, with `Mapper#expand`, `Mapper#scope_block` and `Mapper#constraints_block`), given to the evaluate
      # stage in place of Rails' own; `run` runs a composition as an extractor.
      #
      #   # `api_version 2 do … end` is the team's helper for a versioned scope.
      #   Routes = GitHubNext::Projections::Rails::Routes
      #   dsl = Routes::Dsl.rails.define("api_version") do |mapper, expr, call, _options|
      #     version = call.positional.first&.text
      #     options = Routes::Keywords.from_ruby(%(path: "v#{version}", module: "v#{version}"))
      #     mapper.scope_block(expr, options, nil, call.block&.body.to_a)
      #   end
      #   Routes.run { |options| Routes.defaults(options).replace(Routes::STAGE_EVALUATE, Routes.evaluate(dsl)) }
      module Routes
        # The built-in's name.
        EXTRACTOR = "rails-routes"

        # Finds each application's routes file and reads it, its inflections and whether it is API-only.
        STAGE_FILES = "rails-routes/files"
        # Evaluates each routes file with the routing DSL.
        STAGE_EVALUATE = "rails-routes/evaluate"
        # Draws each application's constrained scopes, routes and unresolved declarations as entities.
        STAGE_ENTITIES = "rails-routes/entities"

        # The schema an extraction's items are in.
        API_SCHEMA = "api/v0"

        # What the reader always leaves out, listed in `metadata.limitations`.
        LIMITATIONS = [
          "The routes config/routes.rb declares, read statically: routes a gem adds (devise_for and the like), routes " \
          "built in loops or from computed values, and engines' own routes are listed as unresolved or as their mount, " \
          "not expanded.",
          "Constraint objects and lambdas, and conditions such as `if Rails.env.development?`, are recorded as written, " \
          "not evaluated: a route under a condition is listed with it.",
          "Resource names are singularized and pluralized with ActiveSupport's default inflections plus the irregular, " \
          "uncountable, plural and singular rules the inflections initializer declares.",
          "config.api_only is read from config/application.rb when it is assigned literally.",
          "Routes are listed by path, not in the order Rails matches them."
        ].freeze

        # What a routes file, or one it draws, that doesn't parse fails with.
        UNPARSED = "A routes file doesn't parse as Ruby: fix it, or report it if Ruby runs it"

        # Directories whose routes describe other applications: tests' dummy apps, fixtures, vendored code.
        IGNORED = %w[test tests spec fixtures examples vendor node_modules tmp].freeze

        # The routes files discovered without `inputs.routes`, outside ignored folders.
        DISCOVERED = "**/config/routes.rb"

        # The calls of a routes set that open the block its routes are drawn in.
        DRAWS = %w[draw append prepend].freeze

        module_function

        # The files stage (`STAGE_FILES`): each application's routes file (those `routes` selects, or every
        # application's), its inflections (from the initializer `inflections`, or the one beside it) and whether it is
        # API-only (`Options#routes`, `Options#inflections`).
        def files(routes = nil, inflections = nil)
          Stage.new(STAGE_FILES) { |routing| routing.read_files(routes, inflections) }
        end

        # The evaluate stage (`STAGE_EVALUATE`): each routes file evaluated with the routing `dsl` (Rails' own,
        # `Dsl.rails`, or a team's with helpers of its own).
        def evaluate(dsl = Dsl.rails)
          Stage.new(STAGE_EVALUATE) { |routing| routing.evaluate(dsl) }
        end

        # The entities stage (`STAGE_ENTITIES`): each application's constrained scopes, routes and unresolved
        # declarations.
        def entities
          Stage.new(STAGE_ENTITIES, &:draw)
        end

        # The `rails-routes` built-in: its stages, in order, the files stage given `options` and the evaluate stage
        # Rails' own DSL.
        def defaults(options)
          Pipeline.new([files(options.routes, options.inflections), evaluate(Dsl.rails), entities])
        end

        # The extraction `compose(options)` (a block; `defaults` without one) makes of the revision `request` examines,
        # before the SDK writes it, the definition's inputs read into `Options` first: the built-in's, for `defaults`.
        def extract(request, &compose)
          compose ||= method(:defaults)
          pipeline = compose.call(options(request.definition))
          raise TypeError, "A composition is a Pipeline, not #{pipeline.class}" unless pipeline.is_a?(Pipeline)

          routing = Routing.new(request)
          pipeline.run(routing)
          routing.extraction
        end

        # Runs `compose(options)` (a block; `defaults` without one) as an extractor process: reads the request on stdin
        # and writes the extraction (see `Projections.run`). An extension's is `run { |options| defaults(options)… }`
        # with stages of its own.
        def run(&compose)
          Projections.run { |request| extract(request, &compose) }
        end

        # The application root of a routes file, `""` or ending in `/` (`web/` for `web/config/routes.rb`); nil for any
        # other file.
        def application_root(path)
          return nil unless path.end_with?("config/routes.rb")

          root = path.delete_suffix("config/routes.rb")
          root.empty? || root.end_with?("/") ? root : nil
        end

        # Whether `config/application.rb`'s source `application` sets `config.api_only = true`.
        def api_only?(application)
          application.each_line.any? do |line|
            trimmed = Text.trim(line)
            next false unless trimmed.start_with?("config.api_only")

            rest = Text.trim_start(trimmed.delete_prefix("config.api_only"))
            rest.start_with?("=") && Text.trim(rest[1..].split("#", 2).first.to_s) == "true"
          end
        end

        # Whether a routes file at `path` is in a folder of another application's (tests' dummy apps, vendored code).
        def ignored?(path)
          path.split("/", -1)[...-1].to_a.any? { |segment| IGNORED.include?(segment) }
        end

        # The statements of the routes file `source` (at `path`), frozen through and through: a method is given them,
        # and the expressions and calls in them, as they're written, so one it changes in place raises rather than
        # changes what the next expansion of the same concern, or the next call, is given.
        def parsed(source, path)
          Ractor.make_shareable(Ruby.parse(source, path))
        end

        # The routes, unresolved declarations and constrained scopes of one `Application`, evaluated with `dsl`: an
        # `Evaluated`.
        def evaluated(application, dsl = Dsl.rails)
          statements = unparsed(UNPARSED) { parsed(application.source, application.path) }
          blocks = draw_blocks(statements)
          if blocks.empty?
            Projections.fail(
              "A routes file has no routes.draw block: name the routes files to read with inputs.routes",
              Diagnostic.new(message: "it isn't a Rails routes file", path: application.path)
            )
          end
          directory = application.path.include?("/") ? application.path[0...application.path.rindex("/")] : ""
          load = lambda do |name|
            path = directory.empty? ? "routes/#{name}.rb" : "#{directory}/routes/#{name}.rb"
            source = application.read.call(path)
            source && [path, unparsed(UNPARSED) { parsed(source, path) }]
          end
          mapper = Mapper.new(application.path, application.inflections, application.api_only, load, dsl)
          blocks.each { |block| mapper.run(block) }
          Evaluated.new(routes: mapper.routes, unresolved: mapper.unresolved_declarations, scopes: mapper.scopes)
        end

        # The `api/v0` entities of one application's routes (`evaluated`), at its root directory `app` (`""` at the
        # repository's root): its constrained scopes, routes and unresolved declarations.
        def route_entities(app, evaluated)
          Build.entities(app, evaluated.routes, evaluated.unresolved, evaluated.scopes)
        end

        # What a route reaches and how it is named and qualified, as one line: `photos#show as photo`,
        # `redirect("/articles")`, `mount Sidekiq::Web as sidekiq_web`.
        def signature(route)
          Build.signature(route)
        end

        # The statements of each `routes.draw` (or `append`/`prepend`) block, wherever it is: some applications draw
        # inside another block.
        def draw_blocks(statements)
          statements.flat_map do |statement|
            case statement
            when Ruby::Expr
              call = statement.as_call
              next [] unless call&.block

              routes = call.receiver && call.receiver.text.end_with?("routes")
              routes && DRAWS.include?(call.name) ? [call.block.body] : draw_blocks(call.block.body)
            when Ruby::Conditional then draw_blocks(statement.then_body) + draw_blocks(statement.else_body)
            else []
            end
          end
        end

        # The block's result; a syntax error it raises fails for `summary` at the line it names.
        def unparsed(summary)
          yield
        rescue Ruby::SyntaxError => error
          Projections.fail(summary, Diagnostic.new(message: error.reason, path: error.path, line: error.line))
        end

        # The block's result; any other error it raises fails for `summary`, its message the first error's, at `path`
        # when it names one. A failure it raises is kept, so the more precise summary wins.
        def failing(summary, path = nil)
          yield
        rescue ExtractorFailedError
          raise
        rescue StandardError => error
          Projections.fail(summary, Diagnostic.new(message: error.message, path:))
        end
      end
    end
  end
end
