Rails.application.routes.draw do
  constraints format: /json/ do
    get "/reports/:format", to: "reports#show", format: false
  end
  get "/:id", to: "posts#show", id: /[a-z]+/, constraints: { id: /\d+/ }
  resources :photos, only: [], constraints: { subdomain: "staff" } do
    constraints subdomain: "admin" do
      get :search, on: :collection
    end
  end
end
