# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # One method of the routing DSL: how it evaluates a call, given the `Mapper`, the call's expression (a
        # `Ruby::Expr`, with its line and text), the call (a `Ruby::Call`) and its literal keyword options (`Keywords`,
        # with those `with_options` blocks give it). The expression and the call are frozen through and through, and the
        # options are a copy of its own, so nothing it changes reaches another call. What it answers is ignored; an error
        # it raises fails the extraction. A team's routing helper is one, written in Ruby: it says which routes its call draws with the
        # mapper's utilities (`Mapper#expand`, `#scope_block`, `#constraints_block`, `#run`, `#evaluate`,
        # `#unresolved`).
        class Method
          # How it evaluates a call: anything that responds to `call`.
          attr_reader :evaluate

          # A method evaluated by `evaluate` (or the block). Its positional arguments must be literal, unless
          # `computed_arguments` (a constraint object, say, read as written), and its options literally keyed: a call
          # with a computed one is recorded as unresolved without calling it.
          def initialize(evaluate = nil, computed_arguments: false, &block)
            raise ArgumentError, "A routing method needs an evaluator or a block, not both" if evaluate && block

            @evaluate = evaluate || block
            raise ArgumentError, "A routing method needs an evaluator that responds to call" unless @evaluate.respond_to?(:call)

            @computed_arguments = computed_arguments
            @checked = true
            @named = false
          end

          # `mount`'s: its arguments are checked when it reads them, and its options are only the pairs with a literal
          # key, others ignored (`mount App => "/path"` keys its application).
          def self.mount(&block)
            method = new(&block)
            method.instance_variable_set(:@checked, false)
            method.instance_variable_set(:@named, true)
            method
          end

          # Whether its positional arguments may be computed (constraint objects, a concern's or drawn file's name are
          # read as written), rather than literal.
          def computed_arguments?
            @computed_arguments
          end

          # Whether its arguments are checked before it runs at all.
          def checked?
            @checked
          end

          # Whether its options are only the pairs with a literal key.
          def named?
            @named
          end

          # Evaluates `call`, made by `expr`, with `mapper` and its `options`.
          def call(mapper, expr, call, options)
            @evaluate.call(mapper, expr, call, options)
          end
        end

        # The routing DSL a `Mapper` evaluates: the methods a routes file calls, by name. `Dsl.rails` is Rails' own; a
        # team's routing helpers are methods of its own beside them. A call of a method it doesn't have is recorded as
        # unresolved.
        class Dsl
          # The HTTP verb methods, each `match` with `via:` its verb.
          VERBS = %w[get post put patch delete options].freeze

          # The blocks a resource's routes are scoped by.
          RESOURCE_BLOCKS = %w[member collection new nested].freeze

          # URL helpers, which add no routes.
          URL_HELPERS = %w[direct resolve].freeze

          # Rails' routing DSL, as ActionDispatch's `Mapper` evaluates it.
          def self.rails
            dsl = new
            VERBS.each do |verb|
              upper = verb.upcase
              dsl.define(verb) { |mapper, expr, call, options| mapper.send(:map_method, expr, call, options, upper) }
            end
            dsl.define("match") { |mapper, expr, call, options| mapper.send(:match_call, expr, call, options) }
            dsl.define("root") { |mapper, expr, call, options| mapper.send(:root, expr, call, options) }
            { "resources" => false, "resource" => true }.each do |name, singleton|
              dsl.define(name) { |mapper, expr, call, options| mapper.send(:resources_call, expr, call, options, singleton) }
            end
            dsl.define("namespace") { |mapper, expr, call, options| mapper.send(:namespace, expr, call, options) }
            dsl.define("scope") { |mapper, expr, call, options| scope(mapper, expr, call, options) }
            dsl.define("controller") do |mapper, expr, call, options|
              controller = call.positional.first
              options.push("controller", controller) if controller
              mapper.scope_block(expr, options, nil, Mapper.block(call))
            end
            dsl.define("defaults", computed_arguments: true) { |mapper, expr, call, _| defaults(mapper, expr, call) }
            dsl.define("constraints", computed_arguments: true) do |mapper, expr, call, _|
              mapper.constraints_block(expr, block_value(expr, call), Mapper.block(call))
            end
            dsl.define("shallow") { |mapper, _, call, _| mapper.send(:shallow_block, Mapper.block(call)) }
            RESOURCE_BLOCKS.each do |name|
              # Without a block, a URL helper or a no-op that adds no routes.
              dsl.define(name) do |mapper, expr, call, _|
                mapper.send(:resource_block, expr, name, call.block.body) if call.block
              end
            end
            dsl.define("concern", computed_arguments: true) { |mapper, expr, call, _| mapper.send(:concern, expr, call) }
            dsl.define("concerns") do |mapper, expr, call, _|
              mapper.send(:concerns_call, expr, call.positional.filter_map(&:names).flatten)
            end
            dsl.define("mount", Method.mount { |mapper, expr, call, options| mapper.send(:mount, expr, call, options) })
            dsl.define("with_options") { |mapper, _, call, options| mapper.send(:with_options, call, options) }
            dsl.define("draw", computed_arguments: true) { |mapper, expr, call, _| mapper.send(:draw, expr, call) }
            URL_HELPERS.each { |name| dsl.define(name) { |*| nil } }
            dsl
          end

          # `scope(path, options) { … }`: its path, the literal positional arguments joined.
          def self.scope(mapper, expr, call, options)
            paths = call.positional.map(&:name)
            return mapper.unresolved(expr.text, expr.line, "Its path is computed") if paths.include?(nil)

            mapper.scope_block(expr, options, paths.empty? ? nil : paths.join("/"), Mapper.block(call))
          end

          # `defaults(value) { … }`: its block, with the defaults it gives.
          def self.defaults(mapper, expr, call)
            value = block_value(expr, call)
            mapper.send(:defaults_block, expr, value ? Keywords.entries(value) : [], Mapper.block(call))
          end

          # What a `defaults` or `constraints` call gives its block: its first positional argument, else its pairs as a
          # hash.
          def self.block_value(expr, call)
            first = call.positional.first
            return first if first

            pairs = call.pairs
            pairs.empty? ? nil : Ruby::Expr.new(kind: :hash, value: pairs, line: expr.line, text: "")
          end
          private_class_method :scope, :defaults, :block_value

          # A DSL of `methods`, each defined as `define` defines it: its name a string, and its method checked.
          def initialize(methods = {})
            @methods = {}
            methods.each { |name, method| define(name, method) }
          end

          # Defines the method `name` (a `Method`, or one made of the block, taking computed positional arguments when
          # `computed_arguments`), replacing any it had; answers the DSL. Anything else raises `ArgumentError` here,
          # whether or not a revision calls it.
          def define(name, method = nil, computed_arguments: false, &block)
            raise ArgumentError, "A routing method is a Method or a block, not both" if method && block
            if method && !method.is_a?(Method)
              raise ArgumentError, "A routing method is a Routes::Method (Routes::Method.new { ... }) or a block, not a #{method.class}"
            end

            @methods[name.to_s] = method || Method.new(computed_arguments:, &block)
            self
          end

          # Removes the method `name`, so its calls are recorded as unresolved; answers the DSL.
          def remove(name)
            @methods.delete(name.to_s)
            self
          end

          # The method `name`, or nil.
          def [](name)
            @methods[name.to_s]
          end

          # The names of its methods, in byte order.
          def names
            @methods.keys.sort
          end

          # A copy (`dup`) has methods of its own, to define more in without changing this one's.
          def initialize_copy(other)
            super
            @methods = @methods.dup
          end
        end
      end
    end
  end
end
