Rails.application.routes.draw do
  resources "cafés" do
    resources :reviews, only: :index
  end
  resources "éclairs" do
    resources :reviews, only: :index
  end
  resources "room٣s" do
    resources :reviews, only: :index
  end
  resources "naïves" do
    resources :reviews, only: :index
  end
end
