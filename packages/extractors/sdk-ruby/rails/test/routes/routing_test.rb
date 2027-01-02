# frozen_string_literal: true

require "fileutils"
require "timeout"
require "tmpdir"
require_relative "../test_helper"

# What the stages share holds up to compositions and inputs the built-in's own never makes: a composition without a
# stage, a declared scope only an ignored application is in, routes files named in another spelling, and stages made by
# hand with values no definition gives.
class RoutingTest < Minitest::Test
  Projections = GitHubNext::Projections
  Routes = Projections::Rails::Routes

  STOREFRONT = File.join(Fixtures::ROUTES, "storefront")

  # What `compose` (the built-in's without a block) writes for the revision in `root`: the extraction, as JSON, or the
  # failure, the log and whether it failed.
  def run_composition(root, inputs = {}, repository: {}, &compose)
    request = Fixtures.request(root, inputs, id: "routes", extractor: "rails-routes", repository:)
    Fixtures.output(request) { |given| Routes.extract(given, &compose) }
  end

  def extraction(root, inputs = {}, repository: {}, &compose)
    written, log, failed = run_composition(root, inputs, repository:, &compose)
    refute failed, written + log
    Projections::Json.parse(written)
  end

  def by_hand(routes, inflections = nil)
    ->(_) { Projections::Pipeline.new([Routes.files(routes, inflections), Routes.evaluate, Routes.entities]) }
  end

  # The entities stage draws the files the evaluate stage evaluated, as the Rust pipeline did: without the evaluate
  # stage, none.
  def test_a_composition_without_the_evaluate_stage_draws_nothing
    drawn = extraction(STOREFRONT) { |options| Routes.defaults(options).without(Routes::STAGE_EVALUATE) }
    assert_empty drawn["entities"]
    assert_equal [{"routes" => "config/routes.rb", "apiOnly" => false}], drawn["metadata"]["applications"]
    assert_equal 0, drawn["metadata"]["unresolved"]
  end

  # A declared scope that holds only an ignored application's routes file (an engine's dummy app) finds no routes, and
  # the subject is absent, as the glob discovered with matched none of the applications' files.
  def test_a_scope_holding_only_an_ignored_application_is_absent
    drawn = Fixtures.routes_repository("monorepo") { |root| extraction(root, repository: {"scope" => ["spec/dummy"]}) }
    assert_equal "absent", drawn["presence"]
    assert_equal ["**/config/routes.rb"], drawn["missingInputs"]
    assert_empty drawn["entities"]
  end

  # A routes file is checked where its path leads, as the Rust built-in checked it, and read and identified by its path
  # as written.
  def test_a_routes_file_named_in_another_spelling_is_found
    ["config/./routes.rb", "config//routes.rb", "config/../config/routes.rb"].each do |path|
      drawn = extraction(STOREFRONT, {"routes" => path})
      assert_equal "present", drawn["presence"], path
      refute drawn.key?("missingInputs"), path
      assert_equal [path], drawn["metadata"]["applications"].map { |application| application["routes"] }, path
      up = drawn["entities"].find { |entity| entity["kind"] == "route" && entity.dig("data", "path") == "/up" }
      assert_equal path, up&.dig("evidence", 0, "source"), path
    end
    # One the revision lacks is missing as written.
    drawn = extraction(STOREFRONT, {"routes" => ["config/./routes.rb", "web/./config/routes.rb"]})
    assert_equal "present", drawn["presence"]
    assert_equal ["web/./config/routes.rb"], drawn["missingInputs"]
  end

  # A repository of two applications, `web` the definition's project and `shared` beside it, and a directory out of it.
  def beside
    Dir.mktmpdir do |root|
      Dir.mktmpdir do |outside|
        { "web/config/routes.rb" => %(get "home", to: "home#show"), "shared/config/routes.rb" => %(get "shared", to: "shared#show"),
          "#{outside}/config/routes.rb" => %(get "secret", to: "secret#show") }.each do |path, route|
          file = File.expand_path(path, root)
          FileUtils.mkdir_p(File.dirname(file))
          File.write(file, "Rails.application.routes.draw do\n  #{route}\nend\n")
        end
        yield root, outside
      end
    end
  end

  # From a nested project, a routes file beside it is read where its path leads, as the Rust built-in read it, and
  # identified as written.
  def test_a_routes_file_beside_the_project_is_read
    beside do |root, _|
      drawn = extraction(root, {"routes" => ["../shared/config/routes.rb", "../shared/gone/config/routes.rb"]},
                         repository: {"project" => "web"})
      assert_equal "present", drawn["presence"]
      assert_equal ["../shared/gone/config/routes.rb"], drawn["missingInputs"]
      assert_equal ["route:../shared:/shared GET"], drawn["entities"].map { |entity| entity["id"] }
      assert_equal "../shared/config/routes.rb", drawn["entities"][0]["evidence"][0]["source"]
      absent = extraction(root, {"routes" => "../shared/gone/config/routes.rb"}, repository: {"project" => "web"})
      assert_equal "absent", absent["presence"]
    end
  end

  # From a nested project, a routes file beside it is read alone: the files beside it (its `config/application.rb`,
  # inflections initializer and the files it draws) aren't the project's files, so they're read as absent, as the Rust
  # built-in read them (its `read_or_fail` looked among `Context::files`, which lists the project's alone), even when
  # the scope holds them: its draws are unresolved, and it isn't API-only.
  def test_the_files_beside_a_routes_file_beside_the_project_are_not_read
    beside do |root, _|
      File.write(File.join(root, "shared/config/routes.rb"), "Rails.application.routes.draw do\n  draw :admin\n  resources :users, only: :new\nend\n")
      FileUtils.mkdir_p(File.join(root, "shared/config/routes"))
      File.write(File.join(root, "shared/config/routes/admin.rb"), %(get "admin", to: "admin#show"\n))
      File.write(File.join(root, "shared/config/application.rb"), "module Shared\n  class Application\n    config.api_only = true\n  end\nend\n")
      drawn = extraction(root, {"routes" => "../shared/config/routes.rb"}, repository: {"project" => "web", "scope" => ["web", "shared"]})
      ids = drawn["entities"].map { |entity| entity["id"] }
      assert_equal ["route:../shared:/users/new GET", "unresolved:../shared:../shared/config/routes.rb:draw :admin"], ids
    end
  end

  # A routes file named with repeated slashes identifies its application as written once: `web//config/routes.rb` is
  # `web`'s, as the Rust built-in named it, cited as written. (The files it draws are named from its spelling,
  # `web//config/routes/support.rb`, which the revision doesn't list, so they stay unresolved, as they did in Rust.)
  def test_a_routes_file_named_with_repeated_slashes_keeps_its_applications_ids
    Fixtures.routes_repository("monorepo") do |root|
      plain = extraction(root, {"routes" => "web/config/routes.rb"})["entities"].map { |entity| entity["id"] }
      doubled = extraction(root, {"routes" => "web//config/routes.rb"})
      ids = doubled["entities"].map { |entity| entity["id"] }
      assert_equal ["web"], ids.map { |id| id.split(":")[1] }.uniq
      assert_equal ["unresolved:web:web//config/routes.rb:draw :support"], ids - plain
      assert_equal ["web//config/routes.rb"], doubled["metadata"]["applications"].map { |application| application["routes"] }
      assert_equal "web//config/routes.rb", doubled["entities"].find { |entity| entity["kind"] == "route" }["evidence"][0]["source"]
    end
  end

  # A routes file a declared scope's glob holds is absent at a revision whose files lack it, as at a comparison's base
  # before it was added, and one under a file where a later revision has a folder is absent too.
  def test_a_declared_routes_file_the_revision_lacks_is_absent
    Fixtures.routes_repository("empty") do |root|
      repository = {"scope" => [".projections-scope-matches-nothing"], "declaredScope" => ["**/config/routes.rb"]}
      base = extraction(root, {"routes" => "web/config/routes.rb"}, repository:)
      assert_equal "absent", base["presence"]
      assert_equal ["web/config/routes.rb"], base["missingInputs"]
      File.write(File.join(root, "config"), "a file where a later revision has a folder\n")
      older = extraction(root, {"routes" => "config/routes.rb"})
      assert_equal "absent", older["presence"]
      assert_equal ["config/routes.rb"], older["missingInputs"]
    end
  end

  # A repository's own `plural` or `singular` rule that backtracks without end fails the extraction, naming the rule
  # and its initializer, rather than publish the names another rule gives in its place, which a faster machine wouldn't.
  def test_an_inflection_rule_that_takes_too_long_fails_the_extraction_naming_it
    Dir.mktmpdir do |root|
      FileUtils.mkdir_p(File.join(root, "config/initializers"))
      File.write(File.join(root, "config/initializers/inflections.rb"),
                 "ActiveSupport::Inflector.inflections(:en) do |inflect|\n  inflect.singular(/^(a{1,9}){1,30}$/, '\\1')\nend\n")
      name = "#{'a' * 30}bs"
      File.write(File.join(root, "config/routes.rb"), "Rails.application.routes.draw do\n  resources :#{name}, only: :show\nend\n")
      request = Fixtures.request(root, {}, id: "routes", extractor: "rails-routes")
      previous = $stderr
      $stderr = StringIO.new
      error = begin
        Timeout.timeout(10) { assert_raises(StandardError) { Routes.extract(request) } }
      ensure
        $stderr = previous
      end

      said = Fixtures.failure(error)
      assert_match(/\AAn inflection rule takes too long to match a resource's name/, said.message)
      assert_equal "config/initializers/inflections.rb", said.first.path
      assert_equal "Inflection rule takes too long to match a word: inflect.singular(/^(a{1,9}){1,30}$/, '\\1')", said.first.message
    end
  end

  # A routes file out of the repository, through a link on its way, or out of the declared scope fails, as the Rust
  # built-in failed: it isn't one the extractor may read.
  def test_a_routes_file_it_may_not_read_fails
    beside do |root, outside|
      failure = ->(routes, **repository) { run_composition(root, {"routes" => routes}, repository: {"project" => "web", **repository}) }
      written, _, failed = failure.call("../../#{File.basename(outside)}/config/routes.rb")
      assert failed
      assert_equal "The anchor \"../../#{File.basename(outside)}/config/routes.rb\" isn't within the repository; name it relative " \
                   "to the project\n", written
      written, _, failed = failure.call("../shared/config/routes.rb", "scope" => ["web"])
      assert failed
      assert_equal "The extractor read shared/config/routes.rb, outside its declared scope (web); declare it in the " \
                   "definition's scope\n", written
      # On Windows a drive-qualified path is no anchor the SDK refuses, but no path it may read either: it fails,
      # never a missing input.
      if Gem.win_platform?
        written, _, failed = failure.call("C:/app/config/routes.rb")
        assert failed, written
        refute_includes written, "missingInputs"
      end
      unless Gem.win_platform?
        File.symlink(outside, File.join(root, "linked"))
        written, _, failed = failure.call("../linked/config/routes.rb")
        assert failed
        assert_equal "Extractor input may not traverse symlinks: linked/config/routes.rb\n", written
      end
    end
  end

  # The files stage refuses what `inputs.routes` and `inputs.inflections` refuse: anything but an array of routes files
  # (nil finds them), and anything but an initializer's path (nil reads each application's own).
  def test_the_files_stage_refuses_values_its_inputs_refuse
    [
      [false, nil, {"routes" => false}],
      ["config/routes.rb", nil, {"routes" => 3}],
      [nil, false, {"inflections" => false}],
      [nil, 3, {"inflections" => 3}]
    ].each do |routes, inflections, inputs|
      input = assert_raises(Projections::ExtractorFailedError) { Routes.options({"inputs" => inputs}) }
      written, _, failed = run_composition(STOREFRONT, &by_hand(routes, inflections))
      assert failed, [routes, inflections].inspect
      assert_equal "#{input.message}\n", written, [routes, inflections].inspect
    end
  end
end
