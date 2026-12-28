Rails.application.routes.draw do
  get "crlf", to: "crlf#show"
  resources :lines,
    only: :index
end
