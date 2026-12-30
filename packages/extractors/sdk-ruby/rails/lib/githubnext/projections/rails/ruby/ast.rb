# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      # The declarative Ruby that Rails keeps its schema and configuration in, read with Ruby's own parser (Prism) and
      # never run: statements of calls with their arguments and blocks, literals, constants, lambdas and conditionals.
      # What it doesn't model it keeps as text (an `:other` expression, an `Other` statement), so a reader can say what
      # it didn't evaluate rather than guess.
      module Ruby
        # An expression, with its line and its source text as written. Its `kind` is `:nil`, `:bool` (`value` true or
        # false), `:str` (`value` the string, `interpolated` when it holds `#{...}`), `:symbol`, `:number` (`value` the
        # number as written, without `_` separators, a negative one starting with `-`), `:regex` (`value` its source),
        # `:array` (`value` its items), `:hash` (`value` its pairs, each a key and a value), `:lambda` (`value` its
        # `Block`), `:const` (`value` its path, `Foo::Bar`), `:call` (`value` its `Call`) or `:other` (operators,
        # assignments, control flow inside expressions).
        Expr = Data.define(:kind, :value, :line, :text, :interpolated) do
          def initialize(kind:, line:, text:, value: nil, interpolated: false)
            super
          end

          # A literal string's or symbol's text, or nil.
          def name
            return value if kind == :symbol || (kind == :str && !interpolated)

            nil
          end

          # A literal string's value, or nil.
          def string
            kind == :str && !interpolated ? value : nil
          end

          # The call it makes, or nil.
          def as_call
            kind == :call ? value : nil
          end

          # Whether it is `nil`.
          def nil_literal?
            kind == :nil
          end

          # Literal strings or symbols: one, or an array of them (including `%w[]` and `%i[]`); nil otherwise.
          def names
            return (name ? [name] : nil) unless kind == :array

            listed = value.map(&:name)
            listed.include?(nil) ? nil : listed
          end

          # Whether it is made only of literals: no calls, constants, interpolation or operators.
          def literal?
            case kind
            when :nil, :bool, :symbol, :number, :regex then true
            when :str then !interpolated
            when :array then value.all?(&:literal?)
            when :hash then value.all? { |key, item| key.literal? && item.literal? }
            else false
            end
          end

          # The value at `key` in a literal hash, by symbol or string key, or nil.
          def get(key)
            return nil unless kind == :hash

            value.find { |candidate, _| candidate.name == key }&.last
          end
        end

        # One argument of a call: `:positional` (`value`), `:pair` (`key: value` or `key => value`) or `:splat`
        # (`*value`, `**value` or `&value`, kept as text).
        Arg = Data.define(:kind, :key, :value)

        # A call: its receiver (an `Expr`, or nil), name, arguments and block (or nil).
        Call = Data.define(:receiver, :name, :args, :block) do
          # Its positional arguments.
          def positional
            args.select { |arg| arg.kind == :positional }.map(&:value)
          end

          # Its keyword arguments and hash pairs, in order, each a key and a value.
          def pairs
            args.select { |arg| arg.kind == :pair }.map { |arg| [arg.key, arg.value] }
          end

          # The keyword argument `key`, or nil.
          def option(key)
            pairs.find { |candidate, _| candidate.name == key }&.last
          end

          # Whether it has a splat.
          def splat?
            args.any? { |arg| arg.kind == :splat }
          end

          # Whether it is `name` without a receiver.
          def is?(name)
            receiver.nil? && self.name == name
          end
        end

        # A `do ... end` or `{ ... }` block (or a lambda's body): its parameters' names and its statements.
        Block = Data.define(:params, :body)

        # `if`/`unless`/`elsif`, or a modifier `if`/`unless`: its condition's text, whether it is negated (`unless`),
        # the line of its keyword, the statements run when the keyword's test passes, and the others.
        Conditional = Data.define(:condition, :negated, :line, :then_body, :else_body)

        # A statement the reader doesn't model (`case`, `def`, `class`, loops, `begin`, assignments), kept as text.
        Other = Data.define(:line, :text)

        # Where Ruby source doesn't parse, and why, read as `path:line: message`.
        class SyntaxError < Error
          # The path the source was read from, its line and the message.
          attr_reader :path, :line, :reason

          def initialize(path, line, reason)
            @path = path
            @line = line
            @reason = reason
            super("#{path}:#{line}: #{reason}")
          end
        end
      end
    end
  end
end
