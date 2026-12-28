Rails.application.routes.draw do
  resources :commented_items
  resource :commented_setting
end
