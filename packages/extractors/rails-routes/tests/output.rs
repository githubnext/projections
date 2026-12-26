//! rails-routes' output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and input,
//! byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_rails_routes::collect;
use projections_extractor_sdk::{Diagnostic, Failed, Summaries, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Copies the directory `from` to `to`.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// Pins what collecting `root` with `inputs` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`),
/// and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let cx = testing::trusted(root, json!({"id": "routes", "extractor": "rails-routes", "inputs": inputs}));
    match testing::extract(&cx, collect) {
        Ok(extraction) => golden(
            &goldens.join(format!("{name}.json")),
            &format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
        ),
        Err(error) => golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n")),
    }
    let diagnostics = cx.diagnostics();
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

/// Routing that exercises what the fixtures don't: gems and Ruby the reader doesn't evaluate, conditions, computed
/// values, constraint objects and lambdas, nested constrained blocks, `with_options`, concerns, mounts and draws.
const MIXED: &str = r#"require "sidekiq/web"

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
  draw :admin
  resources :photos, only: :index, constraints: ->(request) { request.format == :json }
  root to: "home#index", protocol: (Rails.application.config.force_ssl ? "https://" : "http://"), as: "root"
  constraints DOMAINS do
    get "d", to: "d#show"
  end
  get "/old/*rest" => redirect { |params, _| "/new/#{params[:rest]}" }
  get "x", to: "x#show", as: SOME_NAME
  constraints subdomain: "api" do
    resources :reports, only: %i[index show], constraints: { id: /\d+/ } do
      constraints format: :json do
        get :preview, on: :member
      end
    end
    namespace :admin, constraints: { ip: /10\./ } do
      resources :users, only: :index
    end
  end
  concern :commentable do
    resources :comments, only: %i[index create]
  end
  resources :posts, concerns: :commentable, constraints: { id: /\d+/ } do
    resources :tags, only: :index
  end
  concerns :missing_concern
  with_options controller: "pages" do |pages|
    pages.get "help", action: :help
    pages.get "faq", action: :faq, as: :questions
  end
  scope ":locale", locale: /en|fr/ do
    resources :people, path_names: { new: "nouveau" }
  end
  direct :homepage do
    "https://example.com"
  end
  match "photos/:id", to: "photos#show", via: %i[get post]
  get "/~:user" => "users#show", :as => "user"
  get "/~:user" => "users#legacy"
end
"#;

const ADMIN: &str = r#"namespace :admin do
  resources :audits, only: %i[index show]
  draw :admin
end
"#;

const INFLECTIONS: &str = r#"ActiveSupport::Inflector.inflections(:en) do |inflect|
  inflect.irregular "person", "people"
  inflect.uncountable %w[equipment]
  inflect.acronym "API"
end
"#;

#[test]
fn rails_routes_output_is_pinned() {
    let scratch = tempfile::tempdir().unwrap();
    let root = |name: &str| {
        let root = scratch.path().join(name);
        fs::create_dir_all(&root).unwrap();
        root
    };

    // Each fixture application at the root.
    for app in ["storefront", "api"] {
        let at = root(app);
        copy(&fixtures().join(app), &at);
        check(app, &at, json!({}));
    }

    // Several applications, discovered, and one under a test folder that isn't.
    let monorepo = root("monorepo");
    copy(&fixtures().join("storefront"), &monorepo.join("web"));
    copy(&fixtures().join("api"), &monorepo.join("services/api"));
    write(
        &monorepo,
        "spec/dummy/config/routes.rb",
        "Rails.application.routes.draw do\n  get \"dummy\"\nend\n",
    );
    write(&monorepo, "mixed/config/routes.rb", MIXED);
    write(&monorepo, "mixed/config/routes/admin.rb", ADMIN);
    write(&monorepo, "mixed/config/initializers/inflections.rb", INFLECTIONS);
    write(
        &monorepo,
        "mixed/config/application.rb",
        "module Mixed\n  class Application < Rails::Application\n    config.api_only = true\n  end\nend\n",
    );
    check("monorepo", &monorepo, json!({}));
    check("mixed", &monorepo, json!({"routes": "mixed/config/routes.rb"}));
    check(
        "selected",
        &monorepo,
        json!({"routes": ["web/config/routes.rb", "missing/config/routes.rb", "services/api/config/routes.rb"]}),
    );
    check(
        "inflections",
        &monorepo,
        json!({"routes": ["web/config/routes.rb"], "inflections": "mixed/config/initializers/inflections.rb"}),
    );
    check("selected-missing", &monorepo, json!({"routes": "missing/config/routes.rb"}));
    check("selected-none", &monorepo, json!({"routes": []}));

    // A revision without routes, and a routes file that isn't one.
    let empty = root("empty");
    write(&empty, "README.md", "No application yet\n");
    check("absent", &empty, json!({}));
    let broken = root("broken");
    write(&broken, "config/routes.rb", "puts \"no routes here\"\n");
    check("not-routes", &broken, json!({}));
    write(
        &broken,
        "config/initializers/inflections.rb",
        "ActiveSupport::Inflector.inflections { |i| i.human \"x\", \"y\" }\n",
    );
    write(
        &broken,
        "config/routes.rb",
        "Rails.application.routes.draw do\n  resources :people\nend\n",
    );
    check("unread-inflection", &broken, json!({}));
}

#[test]
fn a_routes_file_that_doesnt_parse_fails_at_its_line() {
    let directory = tempfile::tempdir().unwrap();
    write(
        directory.path(),
        "config/routes.rb",
        "Rails.application.routes.draw do\n  get \"up\", to: \"health#show\"\n",
    );
    let cx = testing::trusted(directory.path(), json!({"id": "routes", "extractor": "rails-routes", "inputs": {}}));
    let error = testing::extract(&cx, collect).unwrap_err();
    // Its summary is the built-in's own words; the syntax error is its first error, at the block that isn't closed.
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "A routes file doesn't parse as Ruby: fix it, or report it if Ruby runs it"
    );
    assert_eq!(
        failed.first,
        Some(Diagnostic::new("this block is never closed").at("config/routes.rb", Some(1)))
    );
}
