Billing::Engine.routes.draw do
  root to: "invoices#index"
  resources :invoices, only: %i[index show] do
    resources :payments, only: :create
  end
  resources :quizzes, only: :index
  resource :plan, only: %i[show update]
end
