Rails.application.routes.draw do
  scope format: "html",
    constraints: {
      page: /\d+/,
      user: USERNAME
    } do
    constraints format: :xml do
      get "/feed" => "feeds#show"
    end
    constraints id: DOMAINS do
      get "/domains/:id" => "domains#show"
    end
    constraints identifier: ORIGINS do
      get "/origins/:identifier" => "origins#show"
    end
    constraints AdminConstraint.new(role: :admin) do
      get "/admin" => "admin#index"
    end
    namespace :mod do
      constraints id: DOMAINS do
        patch "/domains/:id" => "domains#update"
      end
    end
    get "/~:user" => "users#show"
  end
end
