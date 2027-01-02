# frozen_string_literal: true

require_relative "../test_helper"

# The factories work as their inputs do: the files stage rejects what the definition's inputs reject, before it reads
# anything, and a pipeline made by hand from the options the definition gives reads the routes as it does.
class RoutesFactoriesTest < Minitest::Test
  Projections = GitHubNext::Projections
  Routes = Projections::Rails::Routes

  EMPTY = File.join(__dir__, "..", "fixtures", "routes", "empty")
  STOREFRONT = File.join(Fixtures::ROUTES, "storefront")

  # What `compose` writes for the revision in `root` with `inputs`: the extraction, the log and whether it failed.
  def run_composition(root, inputs = {}, &compose)
    request = Fixtures.request(root, inputs, id: "routes", extractor: "rails-routes")
    Fixtures.output(request) { |given| Routes.extract(given, &compose) }
  end

  def by_hand(options)
    Projections::Pipeline.new([Routes.files(options.routes, options.inflections), Routes.evaluate(Routes::Dsl.rails), Routes.entities])
  end

  def test_the_files_stage_rejects_what_the_inputs_reject_before_reading_anything
    [
      [Routes::Options.new(routes: []), {"routes" => []}],
      [Routes::Options.new(routes: [""]), {"routes" => ""}],
      [Routes::Options.new(routes: ["config/routes.rb", " "]), {"routes" => ["config/routes.rb", " "]}],
      [Routes::Options.new(inflections: ""), {"inflections" => ""}]
    ].each do |given, inputs|
      input = assert_raises(Projections::ExtractorFailedError) { Routes.options({"inputs" => inputs}) }
      written, _, failed = run_composition(EMPTY) { |_| by_hand(given) }
      assert failed, inputs.inspect
      assert_equal "#{input.message}\n", written, inputs.inspect
    end
  end

  def test_a_declared_path_with_a_backslash_is_refused
    [{"routes" => "config\\routes.rb"}, {"inflections" => "config\\initializers\\inflections.rb"}].each do |inputs|
      written, _, failed = run_composition(STOREFRONT, inputs) { |options| Routes.defaults(options) }
      assert failed, inputs.inspect
      assert_includes written, "Use / to separate the folders of a declared path, not \\: #{inputs.values.first}", inputs.inspect
    end
  end

  def test_a_pipeline_made_by_hand_reads_the_routes_as_the_definition_does
    [
      {},
      {"routes" => "./config/routes.rb"},
      {"routes" => ["config/routes.rb"], "inflections" => "config/initializers/inflections.rb"},
      {"inflections" => "missing.rb"}
    ].each do |inputs|
      declared = run_composition(STOREFRONT, inputs) { |options| Routes.defaults(options) }
      given = Routes.options({"inputs" => inputs})
      assert_equal declared, run_composition(STOREFRONT) { |_| by_hand(given) }, inputs.inspect
    end
  end
end
