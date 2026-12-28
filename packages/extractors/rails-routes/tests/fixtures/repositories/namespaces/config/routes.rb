Rails.application.routes.draw do
  namespace :admin do
    namespace :reports, path: "r", as: "rep", module: "reporting" do
      get "daily", to: "daily#show"
      resources :exports, only: :index
    end
    namespace "billing" do
      get :overview
    end
    scope module: nil do
      get "help", to: "help#show"
    end
    get "absolute", controller: "/root", action: :show
  end

  namespace :api, path: "/", constraints: { subdomain: "api" } do
    namespace :v1, defaults: { format: :json } do
      resources :users
    end
  end

  namespace :ops, shallow: true do
    resources :hosts do
      resources :checks
    end
  end

  namespace NAMESPACE do
    get "lost"
  end

  scope "admin" do
    get "panel", to: "panel#show"
  end
  scope "a", "b" do
    get "c", to: "c#show"
  end
  scope ["x", "y"] do
    get "z", to: "z#show"
  end
  scope :symbol do
    get "path", to: "symbol#path"
  end
  scope path: "explicit", as: "explicit", module: "explicit", controller: "things", action: "index" do
    get "default"
    get "other", action: :other
  end
  scope as: "named" do
    resources :items, only: :index
    scope as: "deeper" do
      get "deep", to: "deep#show"
    end
  end
  scope "(:locale)" do
    get "optional", to: "optional#show"
  end
  scope "/(:region)/(:locale)" do
    get "regional", to: "regional#show"
  end
  scope "v:version", version: /\d+/ do
    get "versioned", to: "versioned#show"
  end
  scope format: false do
    get "no-format", to: "formats#none"
  end
  scope format: true do
    get "with-format", to: "formats#required"
  end
  scope via: :post do
    match "posted", to: "posted#create"
  end
  scope defaults: { source: "scope" }, origin: "scoped", id: /\d+/ do
    get "defaulted/:id", to: "defaulted#show"
  end
  scope path_names: { new: "neu" } do
    resources :dinge, only: :new
  end
  scope dynamic_path do
    get "never"
  end

  controller :sessions do
    get "login" => :new
    post "login" => :create
    delete "logout" => :destroy
  end
  controller "pages", action: "page" do
    get "page-a"
  end

  defaults format: :json do
    get "defaults-hash", to: "defaults#show"
  end
  defaults({ format: :xml, version: 2 }) do
    get "defaults-parens", to: "defaults#show"
  end
  defaults DEFAULTS do
    get "defaults-const", to: "defaults#show"
  end

  constraints(id: /\d+/) do
    get "constrained/:id", to: "constrained#show"
    get "unconstrained", to: "constrained#index"
  end
  constraints host: "example.com", ip: /192\.168\.\d+\.\d+/ do
    get "hosted", to: "hosted#show"
  end
  constraints lambda { |request| request.ssl? } do
    get "secure-lambda", to: "secure#lambda"
  end
  constraints proc { |request| request.local? } do
    get "local-proc", to: "local#proc"
  end
  constraints ->(request) do
    request.xhr?
  end do
    get "xhr", to: "xhr#show"
  end
  constraints((AdminConstraint.new(role: :admin))) do
    get "doubled", to: "doubled#show"
  end
  constraints Constraints::Staff do
    get "staff", to: "staff#show"
  end
  constraints subdomain: "api" do
    constraints subdomain: "api" do
      get "nested-same", to: "nested#same"
    end
  end
  constraints format: :json do
    get "json-only", to: "json#show"
  end
  constraints format: :json do
    get "json-again", to: "json#again"
  end
  constraints do
    get "empty-constraints", to: "empty#show"
  end
end
