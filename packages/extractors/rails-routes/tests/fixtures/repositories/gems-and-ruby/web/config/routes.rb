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
