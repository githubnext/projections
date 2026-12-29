# frozen_string_literal: true

require_relative "../test_helper"

# The static reader against Rails' own router, and how it lists what it reads.
#
# The rails-routes crate's `tests/fixtures/expected` holds the route tables ActionPack 6.1.7.10's `RouteSet` builds from
# each fixture (`tests/fixtures/oracle.rb` printed them), so these tests check that the reader reproduces Rails' routing
# semantics (names, paths, controllers, actions and their order), not merely its own earlier output.
class RoutesTest < Minitest::Test
  Projections = GitHubNext::Projections
  Routes = Projections::Rails::Routes
  Ruby = Projections::Rails::Ruby
  Inflections = Projections::Rails::Inflections

  # Reads a file of the crate's fixtures, nil when it doesn't exist.
  READ = lambda do |relative|
    path = File.join(Fixtures::ROUTES, relative)
    File.file?(path) ? File.read(path, encoding: Encoding::UTF_8) : nil
  end

  NONE = ->(_) {}

  # The `Evaluated` routes of the application in the crate's `fixtures/<app>`.
  def evaluated(app)
    inflections = Inflections.new
    initializer = "#{app}/config/initializers/inflections.rb"
    source = READ.call(initializer)
    inflections.read(Ruby.parse(source, initializer)) if source
    path = "#{app}/config/routes.rb"
    application = READ.call("#{app}/config/application.rb")
    Routes.evaluated(Routes::Application.new(root: "", path:, source: READ.call(path), api_only: application ? Routes.api_only?(application) : false,
                                             inflections:, read: READ))
  end

  # One route as both sides can state it: name, verbs, pattern, controller, action and endpoint.
  def rails(app)
    Projections::Json.parse(READ.call("expected/#{app}.json")).map do |route|
      endpoint = route["redirect"].is_a?(String) ? "redirect" : route["endpoint"]
      verb = route["verb"]
      [route["name"], verb.empty? ? "ANY" : verb, route["path"], route["controller"], route["action"], endpoint]
    end
  end

  def read_statically(routes)
    routes.map do |route|
      endpoint = route.endpoint&.start_with?("redirect(") ? "redirect" : route.endpoint
      [route.name, route.verbs.join("|"), route.pattern, route.controller, route.action, endpoint]
    end
  end

  # The application in `web/` whose routes file is `source`, reading the files it draws with `read`.
  def application(source, read = NONE, inflections = Inflections.new)
    Routes::Application.new(root: "web/", path: "web/config/routes.rb", source:, api_only: false, inflections:, read:)
  end

  def entities(source, read = NONE)
    Routes.route_entities("web", Routes.evaluated(application(source, read)))
  end

  def entity(entities, id)
    entities.find { |found| found["id"] == id } || flunk("#{id}: #{entities.map { |found| found['id'] }}")
  end

  def test_reproduces_rails_route_tables
    %w[storefront api].each do |app|
      evaluated = evaluated(app)
      assert_empty evaluated.unresolved, app
      actual = read_statically(evaluated.routes)
      expected = rails(app)
      actual.zip(expected).each_with_index { |(a, e), index| assert_equal e, a, "#{app}: route #{index}" }
      assert_equal expected.length, actual.length, "#{app}: route count"
    end
  end

  GEMS_AND_RUBY = <<~'RUBY'
    require "sidekiq/web"

    Rails.application.routes.draw do
      devise_for :users, controllers: { sessions: "users/sessions" }
      authenticate :user, ->(user) { user.admin? } do
        mount Sidekiq::Web => "/sidekiq"
      end
      %w[about terms].each do |page|
        get page, to: "pages##{page}"
      end
      get "status/#{ENV["REGION"]}", to: "status#show"
      if Rails.env.development?
        mount LetterOpenerWeb::Engine, at: "/letter_opener"
      end
      get "/up", to: "rails/health#show", as: :rails_health_check unless ENV["NO_HEALTH"]
      draw :missing
      resources :photos, only: :index, constraints: ->(request) { request.format == :json }
      get "about"
    end
  RUBY

  def test_lists_what_it_cannot_expand_and_keeps_conditions_as_written
    evaluated = Routes.evaluated(application(GEMS_AND_RUBY))
    reasons = evaluated.unresolved.map { |item| [item.line, item.reason] }
    assert_equal 6, reasons.length, reasons.inspect
    assert_includes reasons[0][1], "`devise_for` isn't part of Rails' routing DSL"
    assert_includes reasons[1][1], "`authenticate`"
    assert_equal [8, "Ruby the routes reader doesn't evaluate"], reasons[2]
    assert_includes reasons[3][1], "computed"
    assert_equal [16, "config/routes/missing.rb doesn't exist"], reasons[4]
    assert_includes reasons[5][1], "controller isn't given"
    rows = evaluated.routes.map { |route| ["#{route.verbs.join('|')} #{route.path}", route.name, route.conditions, route.constraints] }
    assert_equal [
      ["ANY /letter_opener", "letter_opener_web", ["if Rails.env.development?"], []],
      ["GET /up", "rails_health_check", ['unless ENV["NO_HEALTH"]'], []],
      ["GET /photos", "photos", [], ["->(request) { request.format == :json }"]]
    ], rows
  end

  def test_lists_routes_by_path_with_their_endpoints_as_signatures
    source = %(Rails.application.routes.draw do\n  resources :photos, only: %i[index show]\n  get "/old", to: redirect("/photos")\n) +
             %(  mount Blog::Engine => "/blog"\n  devise_for :users\nend\n)
    evaluated = Routes.evaluated(application(source))
    assert_equal 1, evaluated.unresolved.length
    entities = Routes.route_entities("web", evaluated)
    rows = entities.map { |found| [found["id"], found["kind"], found["label"], found["data"]["signature"]] }
    assert_equal [
      ["route:web:/photos GET", "route", "GET /photos", "photos#index as photos"],
      ["route:web:/photos/:id GET", "route", "GET /photos/:id", "photos#show as photo"],
      ["route:web:/old GET", "route", "GET /old", 'redirect("/photos") as old'],
      ["mount:web:/blog", "mount", "/blog", "mount Blog::Engine as blog"],
      ["unresolved:web:web/config/routes.rb:devise_for :users", "unresolved", "devise_for :users",
       "`devise_for` isn't part of Rails' routing DSL (it may come from a gem), so its routes aren't expanded"]
    ], rows
    assert_equal 2, entities[0]["evidence"][0]["location"]["line"]
    # A route's verb is words and its path code; a mount is its path, code as undeclared.
    assert_equal [{"text" => "GET ", "format" => "text"}, {"text" => "/photos", "format" => "code"}], entities[0]["labelParts"]
    refute entities[3].key?("labelParts") || entities[3].key?("labelFormat")
  end

  # A repository's case-insensitive inflection rule folds each character by itself, as the Rust reader's did, whether
  # `/i` or an inline `(?i:…)` group makes it so: neither `/^strasse$/i` nor `/^(?i:strasse)$/` singularizes "straße",
  # so its nested resources' parameter stays `:straße_id`, while "strasse" becomes `:street_id`. (The Rust reader is
  # gone, so this states the IDs it gave rather than a capture of them.)
  def test_a_case_insensitive_inflection_rule_names_nested_routes_as_the_rust_reader_did
    source = %(Rails.application.routes.draw do\n  resources :straße, only: [] do\n    resources :lamps, only: :index\n  end\n) +
             %(  resources :strasse, only: [] do\n    resources :lamps, only: :index\n  end\nend\n)
    ['/^strasse$/i', '/^(?i:strasse)$/'].each do |pattern|
      initializer = %(ActiveSupport::Inflector.inflections(:en) do |inflect|\n  inflect.singular(#{pattern}, "street")\nend\n)
      inflections = Inflections.new.read(Ruby.parse(initializer, "web/config/initializers/inflections.rb"))
      routes = Routes.route_entities("web", Routes.evaluated(application(source, NONE, inflections)))
      assert_equal ["route:web:/straße/:straße_id/lamps GET", "route:web:/strasse/:street_id/lamps GET"],
                   routes.map { |found| found["id"] }, pattern
    end
  end

  # A guard a backslash continues onto the next line is read whole, as the Rust reader read it: both clauses reach the
  # route's conditions and its signature, so a change to the second one shows.
  def test_a_guard_continued_with_a_backslash_reaches_the_route_whole
    source = %(Rails.application.routes.draw do\n  if ENV["BETA"] &&\\\n      ENV["REGION"] == "eu"\n) +
             %(    get "/beta", to: "beta#show"\n  end\nend\n)
    route = entities(source).find { |found| found["kind"] == "route" }
    condition = %(if ENV["BETA"] &&\\\n      ENV["REGION"] == "eu")
    assert_equal [condition], route["data"]["conditions"]
    assert_equal "beta#show as beta #{condition}", route["data"]["signature"]
  end

  # A guard whose argument list runs onto the next line is read whole, a `)` in a quoted argument closing nothing, as
  # the Rust reader read it from its tokens: an edit to the second argument changes the route's signature.
  def test_a_guard_with_a_quoted_delimiter_over_two_lines_reaches_the_route_whole
    source = %Q{Rails.application.routes.draw do\n  if enabled?(")",\n      ENV["FEATURE"])\n} +
             %(    get "/beta", to: "beta#show"\n  end\nend\n)
    route = entities(source).find { |found| found["kind"] == "route" }
    condition = %Q{if enabled?(")",\n      ENV["FEATURE"])}
    assert_equal [condition], route["data"]["conditions"]
    assert_equal "beta#show as beta #{condition}", route["data"]["signature"]
  end

  # A word list's words part at any Unicode whitespace, a non-breaking or ideographic space included, as the Rust
  # reader's `split_whitespace` parted them, so the verbs give the same `GET|POST` route ID.
  def test_parts_word_lists_at_unicode_whitespace
    source = %(Rails.application.routes.draw do\n  match "/contact", to: "pages#contact", via: %i[get\u00a0post]\n) +
             %(  match "/help", to: "pages#help", via: %w[get\u3000post]\nend\n)
    assert_equal ["route:web:/contact GET|POST", "route:web:/help GET|POST"], entities(source).map { |found| found["id"] }
  end

  def test_draws_route_files_from_the_routes_folder
    read = ->(path) { path == "web/config/routes/admin.rb" ? %(namespace :admin do\n  resources :users, only: :index\nend\n) : nil }
    evaluated = Routes.evaluated(application(%(Rails.application.routes.draw do\n  draw :admin\nend\n), read))
    assert_empty evaluated.unresolved
    assert_equal "/admin/users", evaluated.routes[0].path
    assert_equal ["web/config/routes/admin.rb", 2], [evaluated.routes[0].source, evaluated.routes[0].line]
  end

  def test_records_computed_requirements_endpoints_and_constraint_objects_as_written
    source = <<~'RUBY'
      Rails.application.routes.draw do
        root to: "home#index", protocol: (Rails.application.config.force_ssl ? "https://" : "http://"), as: "root"
        constraints DOMAINS do
          get "d", to: "d#show"
        end
        get "/old/*rest" => redirect { |params, _| "/new/#{params[:rest]}" }
        get "x", to: "x#show", as: SOME_NAME
      end
    RUBY
    evaluated = Routes.evaluated(application(source))
    assert_equal 1, evaluated.unresolved.length, "a computed name decides the route"
    assert_equal 7, evaluated.unresolved[0].line
    assert_equal ['protocol: (Rails.application.config.force_ssl ? "https://" : "http://")'], evaluated.routes[0].defaults
    assert_equal ["/d", ["DOMAINS"]], [evaluated.routes[1].path, evaluated.routes[1].constraints]
    assert evaluated.routes[2].endpoint.start_with?("redirect { |params, _|")
  end

  def scopes_source(api, admin)
    <<~RUBY
      Rails.application.routes.draw do
        constraints subdomain: "#{api}" do
          resources :photos, only: %i[index show], constraints: { id: /\\d+/ } do
            constraints format: :json do
              get :preview, on: :member
            end
          end
          get "status", to: "status#show"
        end
        constraints subdomain: "#{admin}" do
          namespace :admin, constraints: { ip: /10\\./ } do
            resources :users, only: :index
          end
        end
        get "about", to: "pages#about"
      end
    RUBY
  end

  # The IDs of the entities that differ between `before` and `after`, which have as many.
  def changed(before, after)
    assert_equal before.length, after.length
    before.zip(after).reject { |old, new| old == new }.map { |old, _| old["id"] }
  end

  # A block's constraints are recorded once, on a `scope` entity, so changing them modifies that scope, not every route
  # inside it, nor the scopes nested in it; a route keeps the constraints it or its resource declares.
  def test_a_scopes_constraints_are_recorded_once_on_the_scope
    before = entities(scopes_source("api", "admin"))
    row = lambda do |id|
      found = entity(before, id)
      [found["data"]["signature"], found["data"]["scope"], found["evidence"][0]["location"]["line"]]
    end
    scopes = before.select { |found| found["kind"] == "scope" }.map { |found| [found["id"], found["label"]] }
    assert_equal [["scope:web:/ subdomain", "/"], ["scope:web:/photos format", "/photos"], ["scope:web:/ subdomain #2", "/"],
                  ["scope:web:/admin", "/admin"]], scopes
    assert_equal ['constraints subdomain: "api"', nil, 2], row.call("scope:web:/ subdomain")
    assert_equal ["constraints ip: /10\\./", "scope:web:/ subdomain #2", 11], row.call("scope:web:/admin")
    # A resource's constraint stays its routes' own, inside a constrained block too.
    assert_equal ["photos#show as photo constraints id: /\\d+/", "scope:web:/ subdomain", 3], row.call("route:web:/photos/:id GET")
    assert_equal ["photos#preview as preview_photo constraints id: /\\d+/", "scope:web:/photos format", 5],
                 row.call("route:web:/photos/:id/preview GET")
    assert_equal ["status#show as status", "scope:web:/ subdomain", 8], row.call("route:web:/status GET")
    assert_equal "scope:web:/admin", row.call("route:web:/admin/users GET")[1]
    assert_nil row.call("route:web:/about GET")[1]
    # A new subdomain changes its scope alone, not the routes or scopes inside it.
    assert_equal ["scope:web:/ subdomain"], changed(before, entities(scopes_source("api2", "admin")))
    assert_equal ["scope:web:/ subdomain #2"], changed(before, entities(scopes_source("api", "staff")))
  end

  def ids_source(outer, first)
    <<~RUBY
      Rails.application.routes.draw do
        scope format: "html"#{outer} do
      #{first}    constraints id: DOMAINS do
            get "/domains/:id" => "domains#show"
          end
          constraints identifier: ORIGINS do
            get "/origins/:identifier" => "origins#show"
          end
          constraints AdminConstraint.new(role: :admin) do
            get "/admin" => "admin#index"
          end
          namespace :mod do
            constraints id: DOMAINS do
              patch "/domains/:id" => "domains#update"
            end
          end
          get "/~:user" => "users#show"
        end
      end
    RUBY
  end

  # A scope's ID comes from what it is, not where it's declared: a `constraints` block is identified by its path and the
  # keys it constrains (or a constraint object), a `scope`, `namespace` or `controller` block by its path. Wrapping the
  # routes in a new constrained block, or adding a block before the others, leaves every other scope's ID as it was.
  def test_a_new_constrained_block_keeps_the_other_scopes_ids
    scopes = ->(found) { found.select { |item| item["kind"] == "scope" }.map { |item| [item["id"], item["data"]["scope"]] } }
    before = entities(ids_source("", ""))
    assert_equal [["scope:web:/ id", nil], ["scope:web:/ identifier", nil], ["scope:web:/ AdminConstraint.new", nil],
                  ["scope:web:/mod id", nil]], scopes.call(before)
    # An enclosing constrained block and a new `constraints` block before the others: each existing scope keeps its
    # ID, now inside the new block.
    after = entities(ids_source(",\n    constraints: {\n      user: USERNAME\n    }",
                                %(    constraints format: :json do\n      get "/feed" => "feeds#show"\n    end\n)))
    outer = "scope:web:/"
    assert_equal [["scope:web:/", nil], ["scope:web:/ format", outer], ["scope:web:/ id", outer], ["scope:web:/ identifier", outer],
                  ["scope:web:/ AdminConstraint.new", outer], ["scope:web:/mod id", outer]], scopes.call(after)
    # Each existing scope's constraints stay its own, not another's.
    ["scope:web:/ id", "scope:web:/ identifier", "scope:web:/ AdminConstraint.new", "scope:web:/mod id"].each do |id|
      assert_equal entity(before, id)["data"]["constraints"], entity(after, id)["data"]["constraints"], id
    end
    # A route in an existing block still names that block.
    assert_equal "scope:web:/ AdminConstraint.new", entity(before, "route:web:/admin GET")["data"]["scope"]
    assert_equal entity(before, "route:web:/admin GET")["data"]["scope"], entity(after, "route:web:/admin GET")["data"]["scope"]
    # A key the enclosing block gains, or a new value for a block's key, changes no scope's ID.
    grown = entities(ids_source(",\n    constraints: {\n      page: /\\d+/,\n      user: USERNAME\n    }",
                                %(    constraints format: :xml do\n      get "/feed" => "feeds#show"\n    end\n)))
    assert_equal scopes.call(after).map(&:first), scopes.call(grown).map(&:first)
  end

  def shared_source(user, shared_id, extra)
    shared, resource = shared_id ? [" id: /\\d+/,", ""] : ["", ", constraints: {id: /\\d+/}"]
    <<~RUBY
      Rails.application.routes.draw do
        scope format: "html",
          constraints: {
            page: /\\d+/,#{shared}
            user: #{user},#{extra}
            subdomain: "www"
          } do
          resources :stories, only: %i[index show]#{resource}
          get "/page/:page" => "home#index"
          get "/~:user" => "users#show", :as => "user"
          get "/~:user/page/:page" => "users#show"
          get "/about" => "about#index"
        end
      end
    RUBY
  end

  # A scope's shared requirements reach only the routes with those segments, as Rails applies them, so editing one key of
  # a shared `constraints:` hash modifies the scope and the routes with that segment, not every route in the block.
  def test_a_shared_constraints_hash_constrains_only_the_segments_each_route_has
    before = entities(shared_source("USERNAME", false, ""))
    signature = ->(id) { entity(before, id)["data"].values_at("signature", "scope") }
    scope = "scope:web:/"
    # Each route lists the requirements of its own segments, in path order; the subdomain stays the scope's.
    assert_equal ["users#show constraints user: USERNAME, page: /\\d+/", scope], signature.call("route:web:/~:user/page/:page GET")
    assert_equal ["about#index as about", scope], signature.call("route:web:/about GET")
    # A resource's requirement for `:id` doesn't reach its index, which has no `:id`, as Rails drops it there.
    assert_equal ["stories#index as stories", scope], signature.call("route:web:/stories GET")
    assert_equal ["stories#show as story constraints id: /\\d+/", scope], signature.call("route:web:/stories/:id GET")
    assert_equal 'constraints page: /\d+/, user: USERNAME, subdomain: "www"', signature.call("scope:web:/").first
    # Editing one key modifies the scope and the routes with that segment.
    assert_equal ["scope:web:/", "route:web:/~:user GET", "route:web:/~:user/page/:page GET"],
                 changed(before, entities(shared_source("Users::NAME", false, "")))
    # A key no route has a segment for modifies the scope alone.
    assert_equal ["scope:web:/"], changed(before, entities(shared_source("USERNAME", false, " code: /\\w+/,")))
    # Moving an identical requirement from a resource into the shared hash (on the same line) leaves its routes as they
    # were.
    assert_equal ["scope:web:/"], changed(before, entities(shared_source("USERNAME", true, "")))
  end

  # As Rails' `nested_options`, a resource's parameter requirement constrains its nested routes' parent parameter.
  def test_a_nested_resource_takes_its_parents_parameter_requirement
    source = <<~'RUBY'
      Rails.application.routes.draw do
        resources :posts, only: [], constraints: { id: /\d+/ } do
          resources :comments, only: :index
        end
        resources :tags, only: [], param: :slug, constraints: { slug: /[a-z]+/ } do
          resources :stories, only: :index
        end
        resources :users, only: [], constraints: { id: USER_ID } do
          resources :hats, only: :index
        end
      end
    RUBY
    evaluated = Routes.evaluated(application(source))
    assert_empty evaluated.unresolved
    assert_equal [
      ["/posts/:post_id/comments", ["post_id: /\\d+/"]],
      ["/tags/:tag_slug/stories", ["tag_slug: /[a-z]+/"]],
      # Only a regular expression is taken over, as in Rails.
      ["/users/:user_id/hats", []]
    ], evaluated.routes.map { |route| [route.path, route.listed_constraints] }
  end

  def winning_source(www)
    <<~RUBY
      Rails.application.routes.draw do
        constraints format: /json/ do
          get "/reports/:format", to: "reports#show", format: false
        end
        get "/:id", to: "posts#show", id: /[a-z]+/, constraints: { id: /\\d+/ }
        resources :photos, only: [], constraints: { subdomain: "#{www}" } do
          constraints subdomain: "admin" do
            get :search, on: :collection
          end
        end
      end
    RUBY
  end

  # Which declaration of a key wins, as Rails merges them: an explicit `:format` segment takes a block's requirement, a
  # route's `constraints:` hash wins over its own shorthand, and a block's request constraint overrides its resource's.
  def test_the_winning_declaration_of_a_constraint_is_the_one_listed
    before = entities(winning_source("www"))
    signature = ->(id) { entity(before, id)["data"]["signature"] }
    assert_equal "reports#show constraints format: /json/", signature.call("route:web:/reports/:format GET")
    assert_equal "posts#show constraints id: /\\d+/", signature.call("route:web:/:id GET")
    assert_equal "photos#search as search_photos", signature.call("route:web:/photos/search GET")
    # The overridden subdomain isn't in effect, so changing it modifies nothing.
    assert_equal before, entities(winning_source("staff"))
  end

  def test_finds_applications_and_api_mode
    assert_equal "", Routes.application_root("config/routes.rb")
    assert_equal "web/", Routes.application_root("web/config/routes.rb")
    assert_nil Routes.application_root("webconfig/routes.rb")
    assert Routes.api_only?("module App\n  class Application\n    config.api_only = true # JSON only\n")
    refute Routes.api_only?("    # config.api_only = true\n    config.api_only = false\n")
  end

  def test_identifies_a_constraints_block_by_its_keys_or_objects
    constraint = ->(key, text) { Routes::Constraint.new(key:, text:, regexp: false, own: false) }
    identity = ->(constraints) { Routes::Paths.identity(constraints, true) }
    assert_equal "id, subdomain", identity.call([constraint.call("subdomain", 'subdomain: "api"'), constraint.call("id", "id: /\\d+/")])
    {
      "AdminConstraint.new(role: :admin)" => "AdminConstraint.new", "((AdminConstraint.new(role: :staff)))" => "AdminConstraint.new",
      "lambda { |request| request.ssl? }" => "lambda", "(->(request) { request.ssl? })" => "->",
      "((AdminConstraint.new))" => "AdminConstraint.new", "DOMAINS" => "DOMAINS", "(DOMAINS)" => "DOMAINS"
    }.each { |text, head| assert_equal head, identity.call([constraint.call(nil, text)]), text }
    assert_nil Routes::Paths.identity([constraint.call("ip", "ip: /10\\./")], false)
  end

  def test_normalizes_paths_derives_endpoints_and_underscores_as_rails_does
    paths = Routes::Paths
    assert_equal ["/", "/photos/new", "/(:locale)", "(/:locale)/photos"],
                 ["", "//photos//new/", "(:locale)", "/(:locale)/photos"].map { |path| paths.normalize_path(path) }
    mapper = Routes::Mapper
    assert_equal ["photos#search", "admin/photo_albums#list", nil, nil],
                 ["photos/search", "/admin/photo-albums/list", "about", "photos/:id"].map { |path| mapper.to_from_path(path) }
    assert_equal ["sidekiq/web", "graphi_ql/rails/engine", "http_client"],
                 ["Sidekiq::Web", "GraphiQL::Rails::Engine", "HTTPClient"].map { |name| mapper.underscore(name) }
  end
end
