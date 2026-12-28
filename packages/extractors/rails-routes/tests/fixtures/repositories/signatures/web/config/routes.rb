Rails.application.routes.draw do
  resources :photos, only: %i[index show]
  get "/old", to: redirect("/photos")
  mount Blog::Engine => "/blog"
  devise_for :users
end
