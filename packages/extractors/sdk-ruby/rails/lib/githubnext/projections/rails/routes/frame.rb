# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # The actions a resource's own scopes name their routes by.
        CANONICAL_ACTIONS = %w[index create new show update destroy].freeze

        # The routing scope a route is declared in: what each `scope`, `namespace`, resource and member block contributes
        # to the routes inside it, as ActionDispatch's `Mapper::Scope` merges it. Its `level` is where a route is being
        # declared (`:plain`, `:resources`, `:resource`, `:nested`, `:member`, `:collection`, `:new` or `:root`), its
        # `format` a route's `(.:format)` suffix (`:optional`, `:required` or `:off`, nil to inherit), its
        # `constraints` the requirements as written (`subdomain: "api"`, `id: /\d+/`, a constraint object: those a
        # resource adds are `own`), its `conditions` the Ruby conditions the routes are declared under
        # (`if Rails.env.development?`), its `shallow_depth` the shallow resources among the enclosing resource scopes
        # and its `scope` the innermost constrained block.
        Frame = Struct.new(
          :path, :shallow_path, :as, :shallow_prefix, :module, :controller, :action, :constraints, :defaults, :conditions,
          :shallow, :level, :resource, :shallow_depth, :only, :except, :via, :format, :scope, keyword_init: true
        ) do
          # The root frame: no path, no scope.
          def self.root
            new(path: "", constraints: [], defaults: [], conditions: [], shallow: false, level: :plain, shallow_depth: 0)
          end

          # A copy, whose lists are its own.
          def copy
            copied = dup
            %i[constraints defaults conditions].each { |field| copied[field] = self[field].dup }
            copied
          end

          # Whether this is a resource's own scope, where nested declarations nest.
          def resource_scope?
            %i[resources resource].include?(level)
          end

          # Whether the scope is a resource's collection, member or new action.
          def resource_method_scope?
            %i[collection member new].include?(level)
          end

          def canonical_action?(action)
            resource_method_scope? && CANONICAL_ACTIONS.include?(action)
          end

          # The parts of a route name, in order, for this level: `Scope#action_name`.
          def action_name(name_prefix, prefix, collection, member)
            case level
            when :nested then [name_prefix, prefix]
            when :collection then [prefix, name_prefix, collection]
            when :new then [prefix, "new", name_prefix, member]
            when :member then [prefix, name_prefix, member]
            when :root then [name_prefix, collection, prefix]
            else [name_prefix, member, prefix]
            end
          end

          # The module-qualified controller: `admin/photos` in `namespace :admin`; a leading `/` opts out of the module.
          def qualify(controller)
            if controller.start_with?("/") then controller[1..]
            elsif self.module then "#{self.module}/#{controller}"
            else controller
            end
          end
        end
      end
    end
  end
end
