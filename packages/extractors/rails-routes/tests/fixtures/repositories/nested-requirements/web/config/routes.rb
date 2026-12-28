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
