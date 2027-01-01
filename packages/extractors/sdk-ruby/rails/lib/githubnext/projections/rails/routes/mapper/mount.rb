# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # `mount`: a Rack application or engine at a path, named as Rails names it.
        class Mapper
          class << self
            # ActiveSupport's `underscore`: `Sidekiq::Web` is `sidekiq/web`.
            def underscore(name)
              chars = name.gsub("::", "/").chars
              chars.each_with_index.map do |char, index|
                if index.positive? && char.match?(/\p{Upper}/) && underscored?(chars[index - 1], chars[index + 1])
                  "_#{char.downcase}"
                else
                  char.downcase
                end
              end.join
            end

            private

            # Whether an uppercase letter between `previous` and `following` starts a word of its own.
            def underscored?(previous, following)
              previous.match?(/\p{Lower}|[0-9]/) || (previous.match?(/\p{Upper}/) && following.to_s.match?(/\p{Lower}/))
            end
          end

          private

          def mount(expr, call, options)
            app, at = mounted(expr, call, options)
            return unresolved(expr.text, expr.line, "Its application or path is computed") if at.nil? || app.nil_literal?

            frame = top.copy
            path = Paths.normalize_path("#{frame.path}/#{at}")
            name = name_for_action(mount_name(options, app), Mapper.word_path?(at) ? at : nil)
            @names[name] = true if name
            given = options.get("constraints")
            applied = Mapper.applied(frame, given ? Keywords.constraints(given) : [], path)
            @routes << Route.new(
              verbs: ["ANY"], path:, pattern: path, controller: nil, action: nil, endpoint: app.text, name:,
              constraints: applied.constraints, listed_constraints: applied.listed, defaults: frame.defaults.dup,
              conditions: frame.conditions.dup, mount: true, source: @source, line: expr.line, scope: applied.scope
            )
            nil
          end

          # The application a `mount` call mounts and the path it mounts it at (nil when it isn't literal): its first
          # positional argument and `at:`, or its first pair with a computed key (`App => "/path"`).
          def mounted(expr, call, options)
            app = call.positional.first
            return [app, options.take("at")&.name] if app

            pair = call.pairs.find { |key, _| key.name.nil? }
            return [pair.first, pair.last.name] if pair

            [Ruby::Expr.new(kind: :nil, line: expr.line, text: ""), nil]
          end

          # The name a mount is given: `as:`, or a Rails engine's `engine_name`, by default its namespace underscored.
          def mount_name(options, app)
            return nil if options.falsy?("as")

            as = options.name("as")
            return as if as
            return nil unless app.kind == :const

            Mapper.underscore(app.value.delete_suffix("::Engine")).tr("/", "_")
          end
        end
      end
    end
  end
end
