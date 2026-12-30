# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # The built-in's inputs, read once from the definition (`Schema.options`) into what a composition is built
        # from: `schemas`, `inputs.schemas` (or `inputs.schema`, a list of one), the schema files to read, at least one,
        # nil to read the one application's own; `inflections`, `inputs.inflections`, the initializer to read, nil for
        # the schema's application's own; and `snapshot`, `inputs.snapshot`, a pre-exported schema read in place of the
        # schema files.
        Options = Data.define(:schemas, :inflections, :snapshot) do
          def initialize(schemas: nil, inflections: nil, snapshot: nil)
            super
          end
        end

        # Reading the definition's inputs, as the built-in fails on an invalid one.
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

          # That `schemas` names at least one schema file, each a nonempty string without NULs, as `inputs.schemas`
          # must; the files stage checks them so too.
          def check_schemas(schemas)
            schemas.each { |schema| text(schema, "Rails schemas") }
            raise ArgumentError, "inputs.schemas must name at least one schema file" if schemas.empty?
          rescue ArgumentError => error
            invalid_schemas(error)
          end

          # That `inflections` is what `inputs.inflections` must be: a nonempty string without NULs.
          def check_inflections(inflections)
            text(inflections, "inputs.inflections")
          rescue ArgumentError => error
            invalid_inflections(error)
          end

          def invalid_schemas(error)
            Projections.fail(
              "inputs.schemas doesn't name schema files: name each schema to read, such as db/schema.rb, or leave it " \
              "out to find the application's",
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
        # does on an invalid one. With `inputs.snapshot` the others aren't read.
        def options(definition)
          inputs = definition["inputs"].is_a?(Hash) ? definition["inputs"] : {}
          return Options.new(snapshot: snapshot_input(inputs["snapshot"])) if inputs.key?("snapshot")

          given = inputs.key?("schemas") ? inputs["schemas"] : inputs["schema"]
          schemas = schemas_input(given, inputs.key?("schemas") || inputs.key?("schema"))
          Inputs.check_schemas(schemas) if schemas
          inflections = nil
          if inputs.key?("inflections")
            begin
              inflections = Inputs.text(inputs["inflections"], "inputs.inflections")
            rescue ArgumentError => error
              Inputs.invalid_inflections(error)
            end
          end
          Options.new(schemas:, inflections:)
        end

        def snapshot_input(value)
          Inputs.text(value, "inputs.snapshot")
        rescue ArgumentError => error
          Projections.fail("inputs.snapshot isn't a file's path: set it to the pre-exported schema's", error.message)
        end

        def schemas_input(given, named)
          return nil unless named
          return [given] if given.is_a?(String)

          Inputs.strings(given, "Rails schemas")
        rescue ArgumentError => error
          Inputs.invalid_schemas(error)
        end
        private_class_method :snapshot_input, :schemas_input
      end
    end
  end
end
