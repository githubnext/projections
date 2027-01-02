# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # The built-in's inputs, read once from the definition (`Routes.options`) into what a composition is built from,
        # the files stage's: `routes`, `inputs.routes` as written (a single path as a list of one), the routes files to
        # read, nil to find every application's `config/routes.rb`; and `inflections`, `inputs.inflections` as written,
        # the inflections initializer every application's resources are named with, nil to read each application's
        # `config/initializers/inflections.rb`. (A routing call's keyword options are `Keywords`.)
        Options = Data.define(:routes, :inflections) do
          def initialize(routes: nil, inflections: nil)
            super
          end
        end

        # Reading the definition's inputs, as the built-in fails on an invalid one. The checks here are the ones the
        # files stage makes too, so a value given by hand is checked as its input is.
        module Inputs
          module_function

          # `value` as a nonempty string without NULs, which `label` names; raises `ArgumentError` saying what it must
          # be otherwise.
          def text(value, label)
            raise ArgumentError, "#{label} must be a nonempty string" unless value.is_a?(String)
            raise ArgumentError, "#{label} must be a nonempty string without NULs" if value.match?(/\A[[:space:]]*\z/) || value.include?("\0")

            value
          end

          # `value` as an array of such strings.
          def strings(value, label)
            raise ArgumentError, "#{label} must be an array" unless value.is_a?(Array)

            value.map { |item| text(item, label) }
          end

          # That `routes` are what `inputs.routes` must be: an array of at least one routes file, each a nonempty
          # string without NULs.
          def check_routes(routes)
            strings(routes, "inputs.routes")
            raise ArgumentError, "inputs.routes must name at least one routes file" if routes.empty?
          rescue ArgumentError => error
            invalid_routes(error)
          end

          # That `inflections` is what `inputs.inflections` must be when given (not nil): a nonempty string without
          # NULs.
          def check_inflections(inflections)
            text(inflections, "inputs.inflections") unless inflections.nil?
          rescue ArgumentError => error
            invalid_inflections(error)
          end

          def invalid_routes(error)
            Projections.fail(
              "inputs.routes doesn't name routes files: name each routes file to read, such as config/routes.rb, or " \
              "leave it out to find them",
              error.message
            )
          end

          def invalid_inflections(error)
            Projections.fail(
              "inputs.inflections isn't a file's path: set it to the inflections initializer's, such as " \
              "config/initializers/inflections.rb",
              error.message
            )
          end
        end

        module_function

        # The built-in's inputs, read from the definition (a hash, its `inputs` among them), failing as the built-in
        # does on an invalid one: `inputs.routes`, then `inputs.inflections`.
        def options(definition)
          inputs = definition["inputs"].is_a?(Hash) ? definition["inputs"] : {}
          routes = routes_input(inputs)
          Inputs.check_routes(routes) if routes
          inflections = nil
          if inputs.key?("inflections")
            begin
              inflections = Inputs.text(inputs["inflections"], "inputs.inflections")
            rescue ArgumentError => error
              Inputs.invalid_inflections(error)
            end
          end
          Options.new(routes:, inflections:)
        end

        def routes_input(inputs)
          return nil unless inputs.key?("routes")

          given = inputs["routes"]
          return [given] if given.is_a?(String)

          Inputs.strings(given, "inputs.routes")
        rescue ArgumentError => error
          Inputs.invalid_routes(error)
        end
        private_class_method :routes_input
      end
    end
  end
end
