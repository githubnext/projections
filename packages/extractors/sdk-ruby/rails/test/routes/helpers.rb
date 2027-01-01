# frozen_string_literal: true

require "githubnext/projections/rails"

# The routing helpers of the rails-routes corpus' extension cases (`"dsl": "helpers"` in its goldens.json): a team's own
# methods of the routing DSL, one for each utility a method uses (`scope_block`, `expand`, `constraints_block`,
# `unresolved`, `run`, `evaluate`), its options and a removed method. Their goldens are the Rust library's, whose
# `Method`s these were.
module RouteHelpers
  Routes = GitHubNext::Projections::Rails::Routes
  Ruby = GitHubNext::Projections::Rails::Ruby

  module_function

  # Rails' DSL with the helpers.
  def dsl
    dsl = Routes::Dsl.rails
    # `api_version N do … end`: its routes under `vN`, their path, controller module and name.
    dsl.define("api_version") do |mapper, expr, call, _options|
      version = call.positional.first&.text.to_s
      options = Routes::Keywords.from_ruby(%(path: "v#{version}", module: "v#{version}", as: "v#{version}"))
      mapper.scope_block(expr, options, nil, body(call))
    end
    # `health_check`: one line of Rails routing.
    dsl.define("health_check") do |mapper, expr, _call, _options|
      mapper.expand(expr, 'get "/up", to: "rails/health#show", as: :rails_health_check')
    end
    # `probes`: several lines, all at the helper's line.
    dsl.define("probes") do |mapper, expr, _call, _options|
      mapper.expand(expr, %(namespace :health do\n  get "live", to: "probes#live"\n  get "ready", to: "probes#ready"\nend\n))
    end
    # `versioned :name, version: N`: a resource's index and show under `vN/name`, its version an option (from
    # `with_options` too).
    dsl.define("versioned") do |mapper, expr, call, options|
      name = call.positional.first&.name
      next mapper.unresolved(expr.text, expr.line, "Its resource isn't named") unless name

      version = options.get("version")&.text || "1"
      mapper.expand(expr, %(resources :#{name}, path: "v#{version}/#{name}", only: %i[index show]))
    end
    # `restricted CONSTRAINT do … end`: its routes under the constraint object it's given, recorded on their scope.
    dsl.define("restricted", computed_arguments: true) do |mapper, expr, call, _options|
      mapper.constraints_block(expr, call.positional.first, body(call))
    end
    # `legacy "/path"`: routes another application serves, listed with why.
    dsl.define("legacy") do |mapper, expr, _call, _options|
      mapper.unresolved(expr.text, expr.line, "Legacy routes are served by the old application")
    end
    # `feature :name do … end`: each call in its block evaluated as the DSL's method of its name, and anything else run.
    dsl.define("feature") do |mapper, _expr, call, _options|
      body(call).each do |statement|
        inner = statement.is_a?(Ruby::Expr) ? statement.as_call : nil
        if inner&.receiver.nil? && inner
          mapper.evaluate(statement, inner)
        else
          mapper.run([statement])
        end
      end
    end
    # `twice do … end`: its block, run twice.
    dsl.define("twice") { |mapper, _expr, call, _options| 2.times { mapper.run(body(call)) } }
    # Without `direct`, its calls are unresolved.
    dsl.remove("direct")
  end

  # The statements of `call`'s block, or none.
  def body(call)
    call.block ? call.block.body : []
  end
end
