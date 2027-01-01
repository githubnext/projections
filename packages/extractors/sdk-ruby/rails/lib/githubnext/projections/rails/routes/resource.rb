# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # A resource as ActionDispatch models it (`Mapper::Resource` and `Mapper::SingletonResource`): its names, paths,
        # controller and actions.
        class Resource
          # The actions a resource has by default: plural or singular, in a full or an API-only application.
          DEFAULT_ACTIONS = {
            [false, false] => %w[index create new show update destroy edit],
            [false, true] => %w[index create show update destroy],
            [true, false] => %w[show create update destroy new edit],
            [true, true] => %w[show create update destroy]
          }.freeze

          # The options `resources` and `resource` read themselves: `as`, `path`, `controller`, `param`, `only` and
          # `except`, each nil when not given.
          Options = Data.define(:as, :path, :controller, :param, :only, :except) do
            def initialize(as: nil, path: nil, controller: nil, param: nil, only: nil, except: nil)
              super
            end
          end

          attr_reader :path, :controller, :param, :singleton, :shallow

          # The resource `entities` (as `resources` or `resource`, `singleton`, names it), in a shallow scope or not, in
          # an API-only application or not, with its `options` (`Resource::Options`), named with `inflections`.
          def initialize(entities, singleton, shallow, api_only, options, inflections)
            name = options.as || entities
            @plural, @singular = singleton ? [inflections.pluralize(name), name] : [name, inflections.singularize(name)]
            # A singleton's controller is plural, from its own name rather than `as:`.
            @controller = options.controller || (singleton ? inflections.pluralize(entities) : entities)
            @path = options.path || entities
            @param = options.param || "id"
            @singleton = singleton
            @shallow = shallow
            @only = options.only
            @except = options.except
            @api_only = api_only
          end

          def action?(action)
            available = @only ? @only.include?(action) : DEFAULT_ACTIONS.fetch([@singleton, @api_only]).include?(action)
            available && !@except&.include?(action)
          end

          def member_name
            @singular
          end

          def collection_name
            if @singleton then @singular
            elsif @singular == @plural then "#{@plural}_index"
            else @plural
            end
          end

          def collection_scope
            @path
          end

          def member_scope
            @singleton ? @path : "#{@path}/:#{@param}"
          end

          def new_scope(new_path)
            "#{@path}/#{new_path}"
          end

          def nested_param
            "#{@singular}_#{@param}"
          end

          def nested_scope
            @singleton ? @path : "#{@path}/:#{nested_param}"
          end
        end
      end
    end
  end
end
