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
