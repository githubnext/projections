Rails.application.routes.draw do
  root to: "home#index", protocol: (Rails.application.config.force_ssl ? "https://" : "http://"), as: "root"
  constraints DOMAINS do
    get "d", to: "d#show"
  end
  get "/old/*rest" => redirect { |params, _| "/new/#{params[:rest]}" }
  get "x", to: "x#show", as: SOME_NAME
end
