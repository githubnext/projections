Rails.application.routes.draw do
  resources :products, only: %i[index show]
  api_version 2 do
    resources :orders, only: %i[index create]
  end
  health_check
  namespace :admin do
    resources :users, only: :index
  end
end
