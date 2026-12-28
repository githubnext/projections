# frozen_string_literal: true

require "sidekiq/web"
require "sidekiq/cron/web"

Rails.application.routes.draw do
  # Health checks for the load balancer.
  get "up" => "rails/health#show", as: :rails_health_check
  get "service-worker" => "rails/pwa#service_worker", as: :pwa_service_worker
  get "manifest" => "rails/pwa#manifest", as: :pwa_manifest

  devise_for :users, controllers: {
    sessions: "users/sessions",
    registrations: "users/registrations",
    omniauth_callbacks: "users/omniauth_callbacks"
  }

  authenticate :user, lambda { |user| user.admin? } do
    mount Sidekiq::Web => "/admin/sidekiq"
  end

  mount ActionCable.server => "/cable"
  mount Flipper::UI.app(Flipper) => "/flipper", constraints: AdminConstraint.new
  mount GraphiQL::Rails::Engine, at: "/graphiql", graphql_path: "/graphql" if Rails.env.development?
  mount LetterOpenerWeb::Engine, at: "/letter_opener" if Rails.env.development?
  mount Billing::Engine, at: "/billing", as: "billing_engine"
  mount PgHero::Engine, at: "pghero"

  post "/graphql", to: "graphql#execute"

  concern :paginatable do
    get "(page/:page)", action: :index, on: :collection, as: ""
  end

  concern :commentable do |options|
    resources :comments, options.merge(only: %i[index create destroy])
  end

  concern :reactable do
    resources :reactions, only: %i[create destroy], shallow: true
  end

  concern :archivable do
    member do
      patch :archive
      patch :unarchive
    end
  end

  root to: "dashboard#show"

  resources :workspaces, param: :slug, except: :destroy do
    member do
      get :settings
      patch :transfer
    end

    collection do
      get :switch
    end

    resources :projects, shallow: true, concerns: %i[archivable paginatable] do
      resources :issues, concerns: [:commentable, :reactable] do
        resources :attachments, only: %i[create destroy]
        resource :assignment, only: %i[create destroy], controller: "issue_assignments"
        post :duplicate, on: :member
        get :export, on: :collection, defaults: { format: :csv }
      end
      resources :milestones, except: %i[new edit]
      resource :board, only: :show
    end

    resources :memberships, path: "members", only: %i[index create update destroy] do
      post :resend, on: :member
    end
    resources :invitations, only: %i[new create], path_names: { new: "invite" }
  end

  resource :profile, only: %i[show edit update] do
    resource :avatar, only: %i[update destroy]
    resources :api_tokens, only: %i[index create destroy], path: "tokens"
  end

  resources :notifications, only: :index do
    patch :read_all, on: :collection
    patch :read, on: :member
  end

  namespace :settings do
    root "general#show"
    resource :billing, only: %i[show update], controller: "billing"
    resources :webhooks
    resources :integrations, only: %i[index show] do
      get "callback/:provider", action: :callback, on: :collection, as: :callback
    end
  end

  scope "/:locale", locale: /en|de|fr|ja/, defaults: { locale: "en" } do
    get "pricing", to: "marketing#pricing"
    get "about", to: "marketing#about"
    get "terms", to: "marketing#terms", as: :terms_of_service
  end

  scope module: "public", path: "p", as: "public" do
    resources :boards, only: :show, param: :token
    get "status", to: "status#index"
  end

  constraints subdomain: /\A(app|www)\z/ do
    get "download/:platform", to: "downloads#show", constraints: { platform: /mac|windows|linux/ }
  end

  constraints(->(request) { request.headers["X-Internal"].present? }) do
    get "internal/metrics", to: "internal/metrics#index"
  end

  get "/blog", to: redirect("https://blog.example.com", status: 301)
  get "/docs/*path", to: redirect { |params, _request| "https://docs.example.com/#{params[:path]}" }
  get "/w/:slug", to: redirect("/workspaces/%{slug}")
  match "/oauth/:provider/callback", to: "sessions#oauth", via: %i[get post], as: :oauth_callback
  match "*unmatched", to: "errors#not_found", via: :all, constraints: lambda { |req| !req.path.start_with?("/rails/") }

  draw :api
  draw :admin

  direct :cdn_image do |model, options|
    if model.respond_to?(:signed_id)
      route_for(:rails_service_blob_proxy, model.signed_id, model.filename, options.merge(host: ENV["CDN_HOST"]))
    else
      signed_blob_id = model.blob.signed_id
      route_for(:rails_blob_representation_proxy, signed_blob_id, model.variation.key, model.filename, options)
    end
  end

  resolve("Workspace") { |workspace, options| route_for(:workspace, workspace.slug, options) }
end
