Rails.application.routes.draw do
  scope format: "html",
    constraints: {
      page: /\d+/,
      user: USERNAME, code: /\w+/,
      subdomain: "www"
    } do
    resources :stories, only: %i[index show], constraints: {id: /\d+/}
    get "/page/:page" => "home#index"
    get "/~:user" => "users#show", :as => "user"
    get "/~:user/page/:page" => "users#show"
    get "/about" => "about#index"
  end
end
