# frozen_string_literal: true

require_relative "../test_helper"
require "githubnext/projections/rails"

# The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's routing helpers composed on top
# of the built-in's default composition, through the public library alone, without changing the built-in. Its helpers
# are the example the README's "Extending" section shows.
class RoutesExtendTest < Minitest::Test
  Projections = GitHubNext::Projections
  Routes = Projections::Rails::Routes

  FIXTURES = File.join(__dir__, "..", "fixtures", "routes")

  # The team's helpers: `api_version N do … end` scopes its routes under `vN` (path, controller module and name), and
  # `health_check` draws the health route every service has.
  def self.helpers
    dsl = Routes::Dsl.rails
    dsl.define("api_version") do |mapper, expr, call, _options|
      version = call.positional.first&.text.to_s
      options = Routes::Keywords.from_ruby(%(path: "v#{version}", module: "v#{version}", as: "v#{version}"))
      mapper.scope_block(expr, options, nil, call.block&.body.to_a)
    end
    dsl.define("health_check") do |mapper, expr, _call, _options|
      mapper.expand(expr, 'get "/up", to: "rails/health#show", as: :rails_health_check')
    end
  end

  # The convention on top of the built-in: its evaluate stage made with the team's helpers.
  def self.compose(options)
    Routes.defaults(options).replace(Routes::STAGE_EVALUATE, Routes.evaluate(helpers))
  end

  # A stage of the team's own, for compositions.
  def self.mine
    Projections::Stage.new("mine") { nil }
  end

  def extract(fixture, inputs = {}, &compose)
    request = Fixtures.request(File.join(FIXTURES, fixture), inputs, id: "routes", extractor: "rails-routes")
    capture { Routes.extract(request, &compose) }
  end

  # The entities `compose` draws of the application whose routes file is the extend fixture's, by ID.
  def entities(&compose)
    extract("extend", &compose)["entities"].to_h { |entity| [entity["id"], entity] }
  end

  # Runs the block with the log (standard error) set aside.
  def capture
    previous = $stderr
    $stderr = StringIO.new
    yield
  ensure
    $stderr = previous
  end

  def test_a_teams_routing_helpers_compose_on_the_default
    built_in = entities { |options| Routes.defaults(options) }
    extended = entities { |options| RoutesExtendTest.compose(options) }

    # The built-in can't know the helpers, so it lists them as unresolved.
    assert_equal 2, built_in.keys.count { |id| id.start_with?("unresolved:") }
    assert_empty(extended.keys.select { |id| id.start_with?("unresolved:") })

    # The versioned scope's routes, with its path, controller module and name.
    index = extended["route:/v2/orders GET"]["data"]
    assert_equal "v2/orders", index["controller"]
    assert_equal "v2_orders", index["name"]
    assert extended.key?("route:/v2/orders POST")
    # The health route, its evidence the helper's call.
    health = extended["route:/up GET"]
    assert_equal "rails/health#show as rails_health_check", health["data"]["signature"]
    assert_equal 6, health["evidence"][0]["location"]["line"]

    # Everything else the built-in draws is there, as the built-in draws it.
    built_in.reject { |id, _| id.start_with?("unresolved:") }.each { |id, entity| assert_equal entity, extended[id], id }
  end

  def test_a_composition_naming_a_stage_it_lacks_fails
    error = assert_raises(ArgumentError) { extract("empty") { |options| Routes.defaults(options).after("routes", RoutesExtendTest.mine) } }
    assert_includes error.message, "a stage after `routes`"
    assert_includes error.message, "rails-routes/files, rails-routes/evaluate, rails-routes/entities"
  end

  def test_a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails
    failing = Projections::Stage.new("fails") { raise "an earlier stage failed" }
    error = assert_raises(ArgumentError) do
      extract("empty") do |options|
        Routes.defaults(options).before(Routes::STAGE_FILES, failing).after("routes", RoutesExtendTest.mine)
      end
    end
    assert_includes error.message, "a stage after `routes`, which it doesn't have"
  end

  def test_the_first_missing_stage_is_reported_and_cannot_be_left_out
    error = assert_raises(ArgumentError) do
      Routes.defaults(Routes::Options.new).replace("nope", Projections::Stage.new("mine") { nil }).without("missing nope")
    end
    assert_includes error.message, "a stage in place of `nope`, which it doesn't have"
    refute_includes error.message, "missing nope"
  end

  def test_an_expansion_over_several_lines_is_at_the_helpers_line
    expansion = Routes::Dsl.rails.define("health_check") do |mapper, expr, _call, _options|
      mapper.expand(expr, %(namespace :health do\n  get "live", to: "probes#live"\n  get "ready", to: "probes#ready"\nend\n))
    end
    extended = entities { |options| Routes.defaults(options).replace(Routes::STAGE_EVALUATE, Routes.evaluate(expansion)) }
    ["route:/health/live GET", "route:/health/ready GET"].each do |id|
      assert_equal 6, extended[id]["evidence"][0]["location"]["line"], id
    end
  end

  def test_keyword_options_in_ruby_are_only_keyword_options
    assert_equal "v2", Routes::Keywords.from_ruby('path: "v2", module: "v2"').name("module")
    ["123", "", '"v2", path: "v2"', %(path: "v2"\nget "x"), %(path: "v2" do\nend), "**rest"].each do |ruby|
      assert_raises(ArgumentError, GitHubNext::Projections::Rails::Ruby::SyntaxError, ruby.inspect) { Routes::Keywords.from_ruby(ruby) }
    end
  end

  # A method is defined as a `Routes::Method` or a block: anything else (a bare `Proc`) is refused when it's defined,
  # not when a revision first calls it.
  def test_a_method_that_isnt_a_routes_method_is_refused_when_defined
    error = assert_raises(ArgumentError) { Routes::Dsl.rails.define("health_check", ->(_mapper, _expr, _call, _options) {}) }
    assert_match(/Routes::Method .* or a block, not a Proc/, error.message)
    method = Routes::Method.new { |_mapper, _expr, _call, _options| nil }
    assert_same method, Routes::Dsl.rails.define("health_check", method)["health_check"]
  end

  # A DSL made with its methods defines each as `define` does: a symbol names its method as a string does, so the
  # mapper finds it, and what isn't a `Routes::Method` is refused when the DSL is made.
  def test_a_dsl_made_with_methods_defines_each
    method = Routes::Method.new { |_mapper, _expr, _call, _options| nil }
    assert_same method, Routes::Dsl.new(health_check: method)["health_check"]
    error = assert_raises(ArgumentError) { Routes::Dsl.new("health_check" => ->(_mapper, _expr, _call, _options) {}) }
    assert_match(/not a Proc/, error.message)
  end

  # A copy of a call's options has pairs of its own: changing one through the copy leaves the options it was copied
  # from as they were.
  def test_a_copy_of_options_has_pairs_of_its_own
    options = Routes::Keywords.from_ruby('path: "v2", as: "api"')
    copy = options.dup
    copy.pairs.first[1] = copy.pairs.last[1]
    assert_equal [%w[path "v2"], %w[as "api"]], options.pairs.map { |key, value| [key, value.text] }
    assert_equal [%w[path "api"], %w[as "api"]], copy.pairs.map { |key, value| [key, value.text] }
  end

  # Each call in a `with_options` block is given values of its own: a method that changes an inherited value in place
  # (its string, or a list's) leaves the block's, and so the next call's, as written.
  def test_each_call_in_with_options_gets_its_own_inherited_values
    given = []
    dsl = Routes::Dsl.rails.define("api_version") do |_mapper, _expr, _call, options|
      given << [options.name("path").dup, options.names("only").dup]
      options.name("path") << "-changed"
      options.get("only").value << options.get("only").value.first
    end
    Routes::Mapper.new("config/routes.rb", GitHubNext::Projections::Rails::Inflections.new, false, ->(_) {}, dsl).run(
      GitHubNext::Projections::Rails::Ruby.parse(%(with_options path: "v1", only: [:index] do\n  api_version 1\n  api_version 2\nend\n), "config/routes.rb")
    )
    assert_equal [["v1", %w[index]], ["v1", %w[index]]], given
  end

  # A method is given options of its own: changing a key or a value in place leaves the parsed call as written, so a
  # concern expanded again gives the next call the options it declares.
  def test_a_method_changing_its_options_in_place_leaves_the_call_as_written
    given = []
    dsl = Routes::Dsl.rails.define("api_version") do |_mapper, _expr, _call, options|
      key, value = options.pairs.first
      given << [key.dup, value.name.dup]
      key << "_changed"
      value.name << "-changed"
    end
    Routes::Mapper.new("config/routes.rb", GitHubNext::Projections::Rails::Inflections.new, false, ->(_) {}, dsl).run(
      GitHubNext::Projections::Rails::Ruby.parse(%(concern :versioned do\n  api_version path: "v1"\nend\nconcerns :versioned\nconcerns :versioned\n), "config/routes.rb")
    )
    assert_equal [%w[path v1], %w[path v1]], given
  end

  # The expression and call a method is given are frozen through and through: changing an argument, or the text, in
  # place raises, so a concern expanded again gives the next call its arguments as written.
  def test_a_concern_expanded_twice_gives_each_call_its_arguments_as_written
    given = []
    refused = 0
    dsl = Routes::Dsl.rails.define("api_version") do |_mapper, expr, call, _options|
      given << [call.positional.first.value, expr.text]
      [call.positional.first.value, expr.text].each do |text|
        text << "-changed"
      rescue FrozenError
        refused += 1
      end
    end
    source = %(Rails.application.routes.draw do\n  concern :versioned do\n    api_version "v1"\n  end\n  concerns :versioned\n) +
             %(  concerns :versioned\nend\n)
    application = Routes::Application.new(root: "", path: "config/routes.rb", source:, api_only: false,
                                          inflections: GitHubNext::Projections::Rails::Inflections.new, read: ->(_) {})
    Routes.evaluated(application, dsl)
    assert_equal [["v1", 'api_version "v1"'], ["v1", 'api_version "v1"']], given
    assert_equal 4, refused
  end

  # Statements given to the mapper unfrozen (by an extension, or a `draw` loader of its own) are frozen through and
  # through when it runs them: a method can't change a call's arguments in place, so a concern expanded again gives the
  # next call its arguments as written.
  def test_statements_given_unfrozen_are_frozen_before_a_method_sees_them
    given = []
    refused = 0
    dsl = Routes::Dsl.rails.define("api_version") do |_mapper, _expr, call, _options|
      given << call.positional.first.value.dup
      call.positional.first.value << "-changed"
    rescue FrozenError
      refused += 1
    end
    statements = GitHubNext::Projections::Rails::Ruby.parse(
      %(concern :versioned do\n  api_version "v1"\nend\nconcerns :versioned\nconcerns :versioned\n), "config/routes.rb"
    )
    refute Ractor.shareable?(statements)
    Routes::Mapper.new("config/routes.rb", GitHubNext::Projections::Rails::Inflections.new, false, ->(_) {}, dsl).run(statements)
    assert_equal %w[v1 v1], given
    assert_equal 2, refused
    assert Ractor.shareable?(statements)
  end

  # Code a method expands is placed at its line and frozen as a routes file's is: a method it calls can't change the
  # call's arguments or block in place, so the next expansion gives it the call as written.
  def test_code_a_method_expands_gives_the_methods_it_calls_frozen_calls
    sizes = []
    refused = 0
    dsl = Routes::Dsl.rails
      .define("api_version") do |_mapper, _expr, call, _options|
        sizes << call.args.length
        call.args << call.args.first
      rescue FrozenError
        refused += 1
      end
      .define("versioned") { |mapper, expr, _call, _options| 2.times { mapper.expand(expr, 'api_version "v1"') } }
    source = %(Rails.application.routes.draw do
  versioned
end
)
    application = Routes::Application.new(root: "", path: "config/routes.rb", source:, api_only: false,
                                          inflections: GitHubNext::Projections::Rails::Inflections.new, read: ->(_) {})
    Routes.evaluated(application, dsl)
    assert_equal [1, 1], sizes
    assert_equal 2, refused
  end

  # A helper is called where Rails' own methods are, with the call's expression, the call and its literal options (those
  # `with_options` gives it too); its arguments are checked first, and what it raises fails the extraction.
  def test_a_helper_is_called_with_the_call_and_its_options
    given = []
    dsl = Routes::Dsl.rails.define("api_version") do |mapper, expr, call, options|
      given << [expr.line, call.name, call.positional.map(&:text), options.pairs.map { |key, value| [key, value.text] }]
      mapper.scope_block(expr, options, nil, call.block&.body.to_a)
    end
    dsl.define("health_check") { |_mapper, _expr, _call, _options| raise "the helper failed" }
    compose = ->(options) { Routes.defaults(options).replace(Routes::STAGE_EVALUATE, Routes.evaluate(dsl)) }
    error = assert_raises(Projections::StageFailedError) { extract("extend", &compose) }
    assert_equal Routes::STAGE_EVALUATE, error.stage
    assert_equal "the helper failed", error.cause.message
    assert_equal [[3, "api_version", ["2"], []]], given

    with_options = Routes::Dsl.rails.define("api_version") do |_mapper, _expr, _call, options|
      given << options.pairs.map { |key, value| [key, value.text] }
    end
    Routes::Mapper.new("config/routes.rb", GitHubNext::Projections::Rails::Inflections.new, false, ->(_) {}, with_options).run(
      GitHubNext::Projections::Rails::Ruby.parse(%(with_options path: "a", as: "b" do\n  api_version 3, as: "c"\n  api_version VERSION\nend\n), "config/routes.rb")
    )
    assert_equal [%w[as "c"], %w[path "a"]], given.last
  end
end
