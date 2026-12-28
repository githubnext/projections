# frozen_string_literal: true

namespace :api, defaults: { format: :json } do
  namespace :v1 do
    resources :workspaces, only: %i[index show], param: :slug do
      resources :projects, only: %i[index show create update] do
        resources :issues, only: %i[index show create update]
      end
    end
    resource :me, only: :show, controller: :me
    resources :tokens, only: :create
    match "batch", to: "batch#create", via: :post
  end

  namespace :v2 do
    concerns :paginatable
    resources :issues, only: %i[index show], constraints: { id: /[0-9a-f]{8}/ }
    get "search", to: "search#index"
  end

  scope "beta", as: "beta", module: "beta" do
    resources :experiments, only: :index
  end
end
