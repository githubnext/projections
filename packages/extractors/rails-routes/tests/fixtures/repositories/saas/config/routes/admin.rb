# frozen_string_literal: true

namespace :admin do
  root to: "dashboard#index"

  resources :users do
    member do
      post :impersonate
      delete :stop_impersonating
      patch :lock
      patch :unlock
    end
    collection do
      get :export
      post :import
    end
    resources :audit_events, only: :index
  end

  resources :workspaces, only: %i[index show destroy] do
    resources :features, only: %i[index update], controller: "workspace_features"
  end

  resources :feature_flags, path: "flags"
  resources :jobs, only: %i[index show] do
    post :retry, on: :member
  end

  get "reports/:report(.:format)", to: "reports#show", as: :report, report: /signups|revenue|churn/
end
