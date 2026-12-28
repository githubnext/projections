Rails.application.routes.prepend do
  get "maintenance", to: "maintenance#show" if ENV["MAINTENANCE"]
end

Rails.application.routes.draw do
  mount Billing::Engine => "/billing"
  mount Blog::Engine, at: "/blog", as: :journal
  mount Rack::Static.new(nil, urls: ["/assets"]), at: "/static"
  mount ->(env) { [200, {}, ["pong"]] }, at: "/ping"
  mount Api::Root, at: ENV.fetch("API_MOUNT", "/api")

  resources :accounts
end

Rails.application.routes.append do
  match "*path", to: "errors#not_found", via: :all
end
