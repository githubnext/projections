Rails.application.routes.draw do
  health_check
  probes
  api_version 1 do
    resources :orders, only: %i[index show]
    health_check
    api_version 2 do
      get "nested", to: "nested#show"
    end
  end
  api_version VERSION do
    get "computed", to: "computed#show"
  end
  namespace :admin do
    api_version 3 do
      resources :users, only: :index
    end
    probes
  end
  versioned :carts
  versioned :wishlists, version: 4
  with_options version: 5 do
    versioned :coupons
    versioned :gifts, version: 6
  end
  versioned VERSIONED_NAME
  restricted AdminConstraint.new(role: :admin) do
    get "dashboard", to: "dashboard#show"
    restricted subdomain: "ops" do
      get "ops", to: "ops#show"
    end
  end
  restricted do
    get "open", to: "open#show"
  end
  legacy "/old-shop"
  feature :checkout do
    resources :payments, only: :create
  end
  twice do
    get "twice", to: "twice#show"
  end
  resources :shops do
    health_check
    versioned :reviews, version: 2
  end
  if ENV["PROBES"]
    probes
  end
  direct :homepage do
    "https://example.com"
  end
  resolve("Basket") { [:cart] }
  unknown_helper :ignored
end
