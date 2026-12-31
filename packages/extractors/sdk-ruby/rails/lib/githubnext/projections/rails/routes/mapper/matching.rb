# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # `match`, the verb methods and `root`: how one routing call becomes routes, with their paths, names and
        # endpoints (`Mapper#map_match`, `#decomposed_match`, `#add_route`, `#name_for_action` and `Mapping`).
        class Mapper
          # The options `map_match` and `add_route` read themselves.
          MATCH_OPTIONS = %w[controller action path to via format anchor constraints as on defaults internal].freeze

          # The scopes `on:` may name.
          ON = %w[member collection new].freeze

          # A path argument: a string is a path (`kind` `:path`), a symbol an action (`:action`).
          PathArg = Data.define(:kind, :value)
          private_constant :PathArg

          # What a word path is made of: `photos/search`, `photo-albums`.
          WORD = %r{\A(?:\p{Alpha}|\p{N}|[_\-/])+\z}

          class << self
            # Whether `action` is a word path, which names its route's action.
            def word_path?(action)
              WORD.match?(action)
            end

            # `get "photos/search"` without `to:` means `photos#search`.
            def to_from_path(path)
              trimmed = path.delete_suffix("(.:format)").sub(%r{\A/+}, "")
              slash = trimmed.rindex("/")
              return nil unless slash

              controller = trimmed[0...slash]
              action = trimmed[(slash + 1)..]
              word_path?(controller) && word_path?(action) ? "#{controller}##{action}".tr("-", "_") : nil
            end
          end

          private

          # `get`, `post` and the other verb methods: `match` with `via:` the verb.
          def map_method(expr, call, options, verb)
            options.take("via")
            options.push("via", Ruby::Expr.new(kind: :symbol, value: verb.downcase, line: expr.line, text: ""))
            match_call(expr, call, options)
          end

          def match_call(expr, call, options)
            paths = []
            call.positional.each do |arg|
              case arg.kind
              when :str then paths << PathArg.new(kind: :path, value: arg.value)
              when :symbol then paths << PathArg.new(kind: :action, value: arg.value)
              when :array then paths.concat(arg.names.to_a.map { |path| PathArg.new(kind: :path, value: path) })
              end
            end
            if paths.empty?
              # The hash form: `get "about" => "pages#about"`.
              found = call.pairs.find { |key, _| key.string }
              return unresolved(expr.text, expr.line, "It names no path") unless found

              path = found.first.string
              to = found.last
              options = Keywords.new(options.pairs.reject { |key, _| key == path })
              if to.kind == :symbol
                options.push("action", literal_name(to.value, to.line))
              elsif to.kind == :str && !to.value.include?("#")
                options.push("controller", to)
              else
                options.push("to", to)
              end
              paths << PathArg.new(kind: :path, value: path)
            end
            map_match(expr, paths, options)
          end

          def map_match(expr, paths, options)
            on = options.name("on")
            return unresolved(expr.text, expr.line, "`on: :#{on}` isn't member, collection or new") if on && !ON.include?(on)

            via = options.names("via") || top.via
            return unresolved(expr.text, expr.line, "`match` without `via:` raises an error in Rails") unless via

            verbs = via.include?("all") ? ["ANY"] : via.map(&:upcase)
            paths.each do |path|
              route_options = options.dup
              option_path = route_options.name("path")
              if path.kind == :path
                to = !route_options.has?("to") && !route_options.has?("action") && Mapper.to_from_path(path.value)
                route_options.push("to", Ruby::Expr.new(kind: :str, value: to, line: expr.line, text: Text.quoted(to))) if to
                action = path.value
                route_path = path.value
              else
                action = path.value
                route_path = option_path
              end
              decomposed_match(expr, action, route_path, route_options, verbs)
            end
            nil
          end

          def decomposed_match(expr, action, path, options, verbs)
            on = options.name("on")
            if on
              rest = options.without("on")
              return resource_level(expr, on) { decomposed_match(expr, action, path, rest, verbs) }
            end

            case top.level
            when :resources then resource_level(expr, "nested") { decomposed_match(expr, action, path, options, verbs) }
            when :resource then resource_level(expr, "member") { decomposed_match(expr, action, path, options, verbs) }
            else add_route(expr, action, path, options, verbs)
            end
          end

          def path_for_action(action, path)
            scope = top.path
            if path then "#{scope}/#{path}"
            elsif top.canonical_action?(action) then scope
            else "#{scope}/#{action}"
            end
          end

          # `Mapper#name_for_action`: the route's name, or nil.
          def name_for_action(as, action)
            frame = top
            prefix = as || (action unless frame.canonical_action?(action))
            prefix = prefix && !prefix.empty? && prefix != "/" ? Paths.normalize_name(prefix.tr("-", "_")) : nil
            resource = frame.resource
            return nil if resource && as.nil? && action.nil?

            collection, member = resource ? [resource.collection_name, resource.member_name] : [nil, nil]
            parts = frame.action_name(frame.as, prefix, collection, member)
            candidate = parts.compact.reject(&:empty?).join("_")
            return nil if candidate.empty?

            valid = candidate.match?(/\A[A-Za-z_]/)
            as || (valid && !@names.key?(candidate)) ? candidate : nil
          end

          def add_route(expr, action, path, options, verbs)
            frame = top.copy
            raw_path = path_for_action(action, path)
            default_action = options.name("action") || frame.action
            action = Mapper.word_path?(action) ? action : nil
            default_action ||= action.tr("-", "_") if action && !action.include?("/")
            name = options.falsy?("as") ? nil : name_for_action(options.name("as"), action)
            path = Paths.normalize_path(raw_path)
            format_option = options.get("format")
            format = (format_option && Mapper.format_of(format_option)) || frame.format || :optional
            pattern = pattern(path, format)
            controller, action, endpoint = endpoint(options, frame, default_action)
            # Without a controller, a namespace's module is the controller: `namespace :reports do get :sales end`.
            controller = controller ? frame.qualify(controller) : (frame.module unless endpoint)
            if endpoint.nil? && (controller.nil? || (action.nil? && !path.include?(":action")))
              missing = controller.nil? ? "controller" : "action"
              return unresolved(expr.text, expr.line, "Its #{missing} isn't given, which raises an error in Rails")
            end

            declared = []
            defaults = frame.defaults.dup
            given = options.get("defaults")
            defaults.concat(Keywords.entries(given)) if given
            options.without(*MATCH_OPTIONS).pairs.each do |key, value|
              if value.kind == :regex
                declared << Keywords.requirement(key, value)
              else
                defaults << Keywords.pair_text(key, value)
              end
            end
            # Rails merges the `constraints:` hash over requirements given as options of their own, so its entries win.
            constraints = options.get("constraints")
            declared.concat(Keywords.constraints(constraints)) if constraints
            applied = Mapper.applied(frame, declared, path)
            @names[name] = true if name
            @routes << Route.new(
              verbs: verbs.dup, path:, pattern:, controller:, action:, endpoint:, name:, constraints: applied.constraints,
              listed_constraints: applied.listed, defaults:, conditions: frame.conditions.dup, mount: false,
              source: @source, line: expr.line, scope: applied.scope
            )
            nil
          end

          # The pattern Rails prints for a route at `path`, with its `format` suffix.
          def pattern(path, format)
            if format == :required then "#{path}.:format"
            elsif format == :optional && !path.end_with?("/", "(.:format)", ".:format") then "#{path}(.:format)"
            else path
            end
          end

          # The route's controller, action and endpoint, by its `to:` (a `"controller#action"` string, an action, or any
          # other endpoint, as written), else its `controller` and `action`.
          def endpoint(options, frame, default_action)
            default_controller = options.name("controller") || frame.controller
            to = options.get("to")
            if to.nil? then [default_controller, default_action, nil]
            elsif to.kind != :str then [nil, nil, to.text]
            elsif to.value.include?("#")
              at = to.value.index("#")
              [to.value[0...at], to.value[(at + 1)..], nil]
            else [default_controller, to.value, nil]
            end
          end

          def root(expr, call, options)
            to = call.positional.first
            options.push("to", to) if to
            options.push("as", literal_name("root", expr.line)) unless options.has?("as")
            options.push("via", literal_name("get", expr.line)) unless options.has?("via")
            paths = [PathArg.new(kind: :path, value: "/")]
            return map_match(expr, paths, options) unless top.resource_scope?

            frame = top.copy
            frame.level = :root
            frame.path = Paths.join_path(frame.path, frame.resource.path)
            within(frame) { map_match(expr, paths, options) }
          end

          def literal_name(name, line)
            Ruby::Expr.new(kind: :symbol, value: name, line:, text: ":#{name}")
          end
        end
      end
    end
  end
end
