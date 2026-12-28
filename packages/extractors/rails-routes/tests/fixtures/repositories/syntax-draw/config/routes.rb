Rails.application.routes.draw do
  get "ok", to: "ok#show"
  draw :broken
end
