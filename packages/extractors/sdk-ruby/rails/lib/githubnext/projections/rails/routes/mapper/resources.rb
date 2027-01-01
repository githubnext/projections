# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # `resources` and `resource`, and the member, collection, new and nested scopes inside them
        # (`Mapper::Resources`).
        class Mapper
          # The options a resource reads itself; the others scope it.
          RESOURCE_OPTIONS = %w[as controller path only except param concerns].freeze

          # The scope of each kind of resource block: its level and its path, by the resource.
          LEVELS = {
            "member" => [:member, ->(resource) { resource.member_scope }],
            "collection" => [:collection, ->(resource) { resource.collection_scope }],
            "new" => [:new, ->(resource) { resource.new_scope("new") }]
          }.freeze

          # The default routes of a resource's member, in order: each verb and action.
          MEMBER_ROUTES = [%w[GET edit], %w[GET show], %w[PATCH update], %w[PUT update], %w[DELETE destroy]].freeze

          private

          def resources_call(expr, call, options, singleton)
            names = call.positional.map(&:name)
            return unresolved(expr.text, expr.line, "Its resource name is computed") if names.empty? || names.include?(nil)

            body = Mapper.block(call)
            names.each { |name| resource(expr, name, options.dup, body, singleton) }
            nil
          end

          # `Mapper#apply_common_behavior_for`, then the resource itself.
          def resource(expr, name, options, body, singleton)
            if options.truthy?("shallow")
              options.take("shallow")
              frame = top.copy
              frame.shallow = true
              return within(frame) { resource(expr, name, options, body, singleton) }
            end
            return resource_level(expr, "nested") { resource(expr, name, options, body, singleton) } if top.resource_scope?

            scope_options = options.without(*RESOURCE_OPTIONS)
            unless scope_options.empty?
              frame = scope(scope_options, nil)
              options = options.only(*RESOURCE_OPTIONS)
              return within(frame) { resource(expr, name, options, body, singleton) }
            end

            frame = top.copy
            frame.level = singleton ? :resource : :resources
            only, except = if options.has?("only") || options.has?("except")
                             [options.names("only"), options.names("except")]
                           else
                             [frame.only, frame.except]
                           end
            given = Resource::Options.new(as: options.name("as"), path: options.name("path"),
                                          controller: options.name("controller"), param: options.name("param"), only:, except:)
            resource = Resource.new(name, singleton, frame.shallow, @api_only, given, @inflections)
            frame.shallow_depth += 1 if resource.shallow
            frame.controller = resource.controller
            frame.resource = resource
            concerns = options.names("concerns") || []
            within(frame) do
              run(body)
              concerns_call(expr, concerns)
              default_routes(expr, resource)
            end
          end

          def default_routes(expr, resource)
            route = ->(verb, action) { decomposed_match(expr, action, nil, Keywords.new, [verb]) }
            unless resource.singleton
              resource_level(expr, "collection") do
                route.call("GET", "index") if resource.action?("index")
                route.call("POST", "create") if resource.action?("create")
              end
            end
            resource_level(expr, "new") { route.call("GET", "new") } if resource.action?("new")
            resource_level(expr, "member") do
              MEMBER_ROUTES.each { |verb, action| route.call(verb, action) if resource.action?(action) }
            end
            resource_level(expr, "collection") { route.call("POST", "create") } if resource.singleton && resource.action?("create")
          end

          # `member`, `collection`, `new` or `nested` with a block.
          def resource_block(expr, kind, body)
            resource_level(expr, kind) { run(body) }
          end

          # `Mapper#shallow?`: inside a shallow scope, except for a singleton.
          def shallow?
            top.shallow && top.resource && !top.resource.singleton
          end

          # `Mapper#shallow_scope`: the shallow path and name prefix replace the scope's own.
          def shallow_frame
            frame = top.copy
            frame.path = frame.shallow_path || ""
            frame.as = frame.shallow_prefix
            frame
          end

          # Runs the block in a resource's member, collection, new or nested scope.
          def resource_level(expr, kind, &body)
            resource = top.resource_scope? ? top.resource : nil
            return unresolved(expr.text, expr.line, "`#{kind}` is only valid inside a resource") unless resource

            shallow = shallow? && (kind == "member" || (kind == "nested" && top.shallow_depth >= 1))
            frame = shallow ? shallow_frame : top.copy
            level, path = LEVELS.fetch(kind, [:nested, ->(nested) { nested.nested_scope }])
            frame.level = level
            frame.path = Paths.join_path(frame.path, path.call(resource))
            nest(frame, resource) if level == :nested
            within(frame, &body)
          end

          # A nested scope's name prefix, and, as `Resources#nested_options`, a regular expression the resource's
          # parameter must match constraining the parent's parameter in its nested routes too (`:post_id` for `:id`).
          def nest(frame, resource)
            frame.as = Paths.join_name(frame.as, resource.member_name)
            constraint = frame.constraints.reverse.find { |found| found.key == resource.param }
            return unless constraint&.regexp

            nested = resource.nested_param
            value = constraint.text.include?(": ") ? constraint.text.split(": ", 2).last : ""
            frame.constraints << Constraint.new(key: nested, text: "#{nested}: #{value}", regexp: true, own: constraint.own)
          end
        end
      end
    end
  end
end
