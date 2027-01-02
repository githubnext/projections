# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # The keyword options of a routing call, in order, each a key and its value (a `Ruby::Expr`), and how they read.
        # A routing method is given them, with those `with_options` blocks give it. (`Options` are the definition's
        # inputs.)
        class Keywords
          # Options that decide which routes exist and where: they must be literal. Others (requirements, defaults,
          # endpoints) are recorded as written.
          STRUCTURAL = %w[
            path as controller action only except via on module param shallow shallow_path shallow_prefix format concerns at
          ].freeze

          # Its options, each a key and its value, in order.
          attr_reader :pairs

          def initialize(pairs = [])
            @pairs = pairs.dup
          end

          # A call's keyword options with literal keys; nil when a key is computed or a splat passes more.
          def self.of(call)
            return nil if call.splat? || call.pairs.any? { |key, _| key.name.nil? }

            new(call.pairs.map { |key, value| [key.name, value] })
          end

          # A call's keyword options with literal keys, ignoring any other pairs.
          def self.named(call)
            new(call.pairs.filter_map { |key, value| [key.name, value] if key.name })
          end

          # Keyword options written in Ruby (`path: "v2", module: "v2"`), as a routing call would take them; raises
          # `ArgumentError` unless `ruby` is only keyword options with literal keys, and `Ruby::SyntaxError` unless it
          # parses.
          def self.from_ruby(ruby)
            statements = Ruby.parse("options #{ruby}\n", "options")
            call = statements.length == 1 && statements.first.is_a?(Ruby::Expr) ? statements.first.as_call : nil
            only = call && call.name == "options" && call.receiver.nil? && call.block.nil? && call.positional.empty? &&
                   !call.args.empty?
            options = only ? of(call) : nil
            raise ArgumentError, "`#{ruby}` isn't only keyword options with literal keys" unless options

            options
          end

          # The value of the option `key`, the first given, or nil.
          def get(key)
            @pairs.find { |name, _| name == key }&.last
          end

          def has?(key)
            @pairs.any? { |name, _| name == key }
          end

          # Removes the option `key` (the first given), answering its value, or nil.
          def take(key)
            index = @pairs.index { |name, _| name == key }
            index && @pairs.delete_at(index).last
          end

          # Adds the option `key`, after the others; answers the options.
          def push(key, value)
            @pairs << [key, value]
            self
          end

          # A string or symbol option.
          def name(key)
            get(key)&.name
          end

          # A string, symbol or array of them.
          def names(key)
            get(key)&.names
          end

          # Whether the option is set to something other than `nil` or `false`.
          def truthy?(key)
            value = get(key)
            !value.nil? && !falsy_value?(value)
          end

          # Whether the option is given as `nil` or `false`.
          def falsy?(key)
            value = get(key)
            !value.nil? && falsy_value?(value)
          end

          # The options but `keys`.
          def without(*keys)
            Keywords.new(@pairs.reject { |name, _| keys.include?(name) })
          end

          # Only the options `keys`.
          def only(*keys)
            Keywords.new(@pairs.select { |name, _| keys.include?(name) })
          end

          def empty?
            @pairs.empty?
          end

          # A copy (`dup`) has options of its own: its list, and each `[key, value]` pair in it.
          def initialize_copy(other)
            super
            @pairs = @pairs.map(&:dup)
          end

          private

          def falsy_value?(value)
            value.kind == :nil || (value.kind == :bool && value.value == false)
          end

          class << self
            # A requirement or default as written: `id: /\d+/`, `format: :json`.
            def pair_text(key, value)
              "#{key}: #{value.text}"
            end

            # The entries of a constraints or defaults option: each pair of a hash, or the whole expression (a lambda
            # or constraint object).
            def entries(value)
              constraints(value).map(&:text)
            end

            # The entries of a constraints option, each with the key it constrains (a computed key or a constraint
            # object has none), as the declaring route's or resource's own until a block takes them.
            def constraints(value)
              return [Constraint.new(key: nil, text: value.text, regexp: false, own: true)] unless value.kind == :hash

              value.value.map do |key, item|
                Constraint.new(key: key.name, text: pair_text(key.name || key.text, item), regexp: item.kind == :regex, own: true)
              end
            end

            # A requirement given as an option of its own: `id: /\d+/`.
            def requirement(key, value)
              Constraint.new(key:, text: pair_text(key, value), regexp: value.kind == :regex, own: true)
            end

            # Whether the arguments that decide `call`'s routes are literal: its positional arguments (unless
            # `computed_positional`) and its structural options. A hash-form path's endpoint
            # (`get "/x" => redirect { ... }`) may be computed.
            def literal_arguments?(call, computed_positional)
              (computed_positional || call.positional.all?(&:literal?)) &&
                call.pairs.all? do |key, value|
                  key.literal? && (value.literal? || !key.string.nil? || (!key.name.nil? && !STRUCTURAL.include?(key.name)))
                end
            end
          end
        end
      end
    end
  end
end
