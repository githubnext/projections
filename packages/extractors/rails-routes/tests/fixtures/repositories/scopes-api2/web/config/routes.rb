Rails.application.routes.draw do
  constraints subdomain: "api2" do
    resources :photos, only: %i[index show], constraints: { id: /\d+/ } do
      constraints format: :json do
        get :preview, on: :member
      end
    end
    get "status", to: "status#show"
  end
  constraints subdomain: "admin" do
    namespace :admin, constraints: { ip: /10\./ } do
      resources :users, only: :index
    end
  end
  get "about", to: "pages#about"
end
