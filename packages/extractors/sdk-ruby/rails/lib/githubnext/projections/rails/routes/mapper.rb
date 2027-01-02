# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # Evaluates a routes file's statements as ActionDispatch's `Mapper` does, with a routing DSL (`Dsl`), without
        # running Ruby: each call adds routes or scopes the calls in its block. What can't be known without running the
        # application (methods from gems, computed arguments, loops) is recorded as unresolved, never guessed. It is
        # what a DSL method (`Method`) works with.
        class Mapper
          # What a statement the reader doesn't evaluate is unresolved for.
          NOT_EVALUATED = "Ruby the routes reader doesn't evaluate"

          # The options `scope` reads itself; others become requirements or defaults.
          SCOPE_OPTIONS = %w[
            path as module controller action constraints defaults shallow shallow_path shallow_prefix only except via format
            path_names
          ].freeze

          # The routes it has drawn, the declarations it has recorded as unresolved and the constrained scopes, in the
          # order they're declared.
          attr_reader :routes, :unresolved_declarations, :scopes

          # A mapper of the routes file `source` (its path) of an application with `inflections`, API-only or not, which
          # loads `config/routes/<name>.rb` for `draw(name)` with `load` (given the name, answering the file's path and
          # statements, or nil when it doesn't exist), evaluating calls with `dsl`.
          def initialize(source, inflections, api_only, load, dsl)
            @stack = [Frame.root]
            @routes = []
            @unresolved_declarations = []
            @names = {}
            @concerns = {}
            @inflections = inflections
            @api_only = api_only
            @source = source
            @load = load
            @dsl = dsl
            @drawing = []
            # Options `with_options` blocks give every call inside them, innermost last.
            @merged = []
            # `with_options` block parameters, whose calls are the mapper's own.
            @aliases = []
            @scopes = []
          end

          # The statements of `call`'s block, or none.
          def self.block(call)
            call.block ? call.block.body : []
          end

          # Records `text`, declared at `line` of the file being read, as a declaration whose routes aren't expanded,
          # for `reason`, under the conditions in effect.
          def unresolved(text, line, reason)
            @unresolved_declarations << Unresolved.new(text:, reason:, source: @source, line:, conditions: top.conditions.dup)
            nil
          end

          # Evaluates the statements of a `draw` block or a routing block. It freezes `statements` through and through, in
          # place, as a routes file's are, so a method can't change them for the next expansion.
          def run(statements)
            Ractor.make_shareable(statements).each do |statement|
              case statement
              when Ruby::Expr
                call = statement.as_call
                if call && (call.receiver.nil? || @aliases.include?(call.receiver.text))
                  evaluate(statement, call)
                else
                  unresolved(statement.text, statement.line, NOT_EVALUATED)
                end
              when Ruby::Conditional then conditional(statement)
              else unresolved(statement.text, statement.line, NOT_EVALUATED)
              end
            end
            nil
          end

          # Evaluates `call`, the call `expr` makes, as the DSL's method of its name does: a method the DSL lacks is
          # recorded as unresolved, and so is a call whose arguments or options are computed where the method needs them
          # literal. It freezes `expr` and `call` through and through, in place, as a routes file's are.
          def evaluate(expr, call)
            Ractor.make_shareable(expr)
            Ractor.make_shareable(call)
            name = call.name
            method = @dsl[name]
            unless method
              reason = "`#{name}` isn't part of Rails' routing DSL (it may come from a gem), so its routes aren't expanded"
              return unresolved(expr.text, expr.line, reason)
            end
            if method.checked? && !Keywords.literal_arguments?(call, method.computed_arguments?)
              return unresolved(expr.text, expr.line,
                                "Its arguments are computed, so its routes aren't known without running the application")
            end

            options = method.named? ? Keywords.named(call) : Keywords.of(call)
            return unresolved(expr.text, expr.line, "Its options are computed") unless options

            # `with_options`: the call's own options win over the block's.
            @merged.reverse_each do |merged|
              merged.pairs.each { |key, value| options.push(key, value) unless options.has?(key) }
            end
            # The method is given options of its own, every key and value (their strings and lists too) a copy, so one
            # it changes in place changes neither the parsed call (a concern expanded again) nor a `with_options`
            # block's (the next call's).
            method.call(self, expr, call, Marshal.load(Marshal.dump(options)))
            nil
          end

          # `scope(path, options) { body }` declared by `expr`: `body` evaluated in the scope `options` (`Keywords`) and
          # `path` open, a constrained scope when they add constraints.
          def scope_block(expr, options, path, body)
            frame = constrained(scope(options, path), expr.line, false)
            within(frame) { run(body) }
          end

          # `constraints(value) { body }` declared by `expr`: `body` evaluated under the requirements or request
          # constraints `value` (a `Ruby::Expr`, or nil) gives (a hash of them, or a constraint object or lambda, recorded
          # as written), a constrained scope identified by what it constrains.
          def constraints_block(expr, value, body)
            frame = top.copy
            frame.constraints.concat(value ? Keywords.constraints(value) : [])
            within(constrained(frame, expr.line, true)) { run(body) }
          end

          # Evaluates `ruby`, routing DSL that `expr` stands for, in the scope in effect, as if it were written at
          # `expr`'s line of the file being read: every statement it holds, however many lines it spans, gives that line
          # as its evidence. How a house helper says which Rails routes it draws.
          def expand(expr, ruby)
            # Placed at `expr`'s line, then frozen through and through again, as a routes file's statements are.
            run(Ractor.make_shareable(Routes.parsed(ruby, @source).map { |statement| at_line(statement, expr.line) }))
          end

          private

          def top
            @stack.last
          end

          # Runs the block with `frame` as the innermost scope.
          def within(frame)
            @stack.push(frame)
            yield
          ensure
            @stack.pop
          end

          # Both branches of `if`/`unless`, each under its condition.
          def conditional(statement)
            holds, fails = statement.negated ? %w[unless if] : %w[if unless]
            [[holds, statement.then_body], [fails, statement.else_body]].each do |keyword, branch|
              frame = top.copy
              frame.conditions << "#{keyword} #{statement.condition}"
              within(frame) { run(branch) }
            end
          end

          # `frame`, a block's scope declared at `line`, as a constrained scope when it adds constraints: they are the
          # scope's, not the routes' own. A `constraints` block (`keyed`) is identified by what it constrains.
          def constrained(frame, line, keyed)
            parent = top
            inherited = parent.constraints.length
            return frame unless frame.constraints.length > inherited

            frame.constraints[inherited..] = frame.constraints[inherited..].map { |constraint| constraint.with(own: false) }
            added = frame.constraints[inherited..]
            # Directly in a resource's block, its routes' paths start with the resource's.
            path = if frame.resource && frame.resource_scope?
                     Paths.join_path(frame.path, frame.resource.collection_scope)
                   else
                     Paths.normalize_path(frame.path)
                   end
            scope = Scope.new(index: @scopes.length, path:, identity: Paths.identity(added, keyed), constraints: added,
                              parent: parent.scope, source: @source, line:)
            @scopes << scope
            frame.scope = scope
            frame
          end

          def concerns_call(expr, names)
            names.each do |name|
              body = @concerns[name]
              if body
                run(body)
              else
                unresolved(expr.text, expr.line, "No concern named `#{name}` is declared before it")
              end
            end
          end

          # `concern :name do … end`: its block, for `concerns`.
          def concern(expr, call)
            name = call.positional.first&.name
            if name && call.block && call.positional.length == 1
              @concerns[name] = call.block.body
            else
              unresolved(expr.text, expr.line, "A concern defined by an object, not a block, isn't expanded")
            end
          end

          def draw(expr, call)
            name = call.positional.first&.name
            name = nil if @drawing.include?(name)
            return unresolved(expr.text, expr.line, "The routes file it draws isn't named literally") unless name

            loaded = @load.call(name)
            return unresolved(expr.text, expr.line, "config/routes/#{name}.rb doesn't exist") unless loaded

            path, statements = loaded
            outer = @source
            @source = path
            @drawing.push(name)
            begin
              run(statements)
            ensure
              @drawing.pop
              @source = outer
            end
          end

          # `with_options(options) { |alias| … }`: its block, each call in it given `options` it doesn't give itself.
          def with_options(call, options)
            return unless call.block

            @merged.push(options)
            @aliases.concat(call.block.params)
            begin
              run(call.block.body)
            ensure
              @aliases.pop(call.block.params.length)
              @merged.pop
            end
          end

          # `shallow { … }`: its block, its resources shallow.
          def shallow_block(body)
            frame = top.copy
            frame.shallow = true
            within(frame) { run(body) }
          end

          # `defaults(…) { … }`: its block, with the `defaults` it gives. It adds no constraints, so it is never a
          # constrained scope.
          def defaults_block(expr, defaults, body)
            frame = top.copy
            frame.defaults.concat(defaults)
            within(constrained(frame, expr.line, true)) { run(body) }
          end

          def namespace(expr, call, options)
            path = call.positional.first&.name
            return unresolved(expr.text, expr.line, "Its name is computed") unless path

            options = options.dup
            as = options.name("as") || path
            path_option = options.take("path")&.name || path
            frame = top.copy
            frame.path = Paths.join_path(frame.path, path_option)
            mod = options.name("module") || path
            scoped = options.without("as", "module")
            scoped.push("module", literal(mod)).push("as", literal(as))
            scoped.push("shallow_path", literal(path_option)).push("shallow_prefix", literal(as))
            within(frame) do
              inner = constrained(scope(scoped, nil), expr.line, false)
              within(inner) { run(Mapper.block(call)) }
            end
          end

          # The frame `scope(path, options)` opens: `Mapper#scope`'s merges.
          def scope(options, path)
            parent = top
            frame = parent.copy
            nested = parent.level == :nested
            path ||= options.name("path")
            frame.path = Paths.join_path(parent.path, path) if path
            as = options.name("as")
            shallow_path = options.name("shallow_path") || (nested ? nil : path)
            shallow_prefix = options.name("shallow_prefix") || (nested ? nil : as)
            frame.shallow_path = Paths.join_path(parent.shallow_path || "", shallow_path) if shallow_path
            frame.shallow_prefix = Paths.join_name(parent.shallow_prefix, shallow_prefix) if shallow_prefix
            frame.as = Paths.join_name(parent.as, as) if as
            child = options.name("module")
            frame.module = parent.module ? "#{parent.module}/#{child}" : child if child
            %w[controller action].each do |key|
              value = options.name(key)
              frame[key.to_sym] = value if value
            end
            constraints = options.get("constraints")
            frame.constraints.concat(Keywords.constraints(constraints)) if constraints
            defaults = options.get("defaults")
            frame.defaults.concat(Keywords.entries(defaults)) if defaults
            frame.shallow = options.truthy?("shallow") if options.has?("shallow")
            if options.has?("only") || options.has?("except")
              frame.only = options.names("only")
              frame.except = options.names("except")
            end
            via = options.names("via")
            frame.via = via if via
            format = options.get("format")
            frame.format = Mapper.format_of(format) if format
            options.without(*SCOPE_OPTIONS).pairs.each do |key, value|
              if value.kind == :regex
                frame.constraints << Keywords.requirement(key, value)
              else
                frame.defaults << Keywords.pair_text(key, value)
              end
            end
            frame
          end

          # `statement`, and everything in it, placed at `line`.
          def at_line(statement, line)
            case statement
            when Ruby::Expr then expr_at_line(statement, line)
            when Ruby::Conditional
              statement.with(line:, then_body: statement.then_body.map { |inner| at_line(inner, line) },
                             else_body: statement.else_body.map { |inner| at_line(inner, line) })
            else statement.with(line:)
            end
          end

          # `expr`, and everything in it, placed at `line`.
          def expr_at_line(expr, line)
            value = case expr.kind
                    when :array then expr.value.map { |item| expr_at_line(item, line) }
                    when :hash then expr.value.map { |key, item| [expr_at_line(key, line), expr_at_line(item, line)] }
                    when :lambda then block_at_line(expr.value, line)
                    when :call then call_at_line(expr.value, line)
                    else expr.value
                    end
            expr.with(line:, value:)
          end

          def call_at_line(call, line)
            args = call.args.map do |arg|
              arg.with(key: arg.key && expr_at_line(arg.key, line), value: expr_at_line(arg.value, line))
            end
            call.with(receiver: call.receiver && expr_at_line(call.receiver, line), args:,
                      block: call.block && block_at_line(call.block, line))
          end

          def block_at_line(block, line)
            block.with(body: block.body.map { |inner| at_line(inner, line) })
          end

          # A literal string option: what `namespace` scopes its block with.
          def literal(text)
            Ruby::Expr.new(kind: :str, value: text, line: 0, text: Text.quoted(text))
          end

          class << self
            # A route's `(.:format)` suffix, as an option `value` sets it: `:required` for `true`, `:off` for `false`,
            # else `:optional`.
            def format_of(value)
              return :optional unless value.kind == :bool

              value.value ? :required : :off
            end
          end
        end
      end
    end
  end
end
