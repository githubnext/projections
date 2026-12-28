Rails.application.routes.draw do
  resources :articles
  resource :session
  resources :comments, only: %i[index new edit]
  resources :tags, except: :index
  namespace :v1 do
    resources :articles, only: %i[index show]
  end
end
