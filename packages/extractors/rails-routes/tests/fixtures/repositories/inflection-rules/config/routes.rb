Rails.application.routes.draw do
  resources :quizzes
  resources :octopi, only: :show
  resource :octopus, only: :show
  resources :equipment, only: %i[index show]
  resources :data, only: :show
  resources :cacti, only: :show
  resources :people, only: :show
  resources :statuses, only: :show
  resources :foos do
    resources :bars, only: :index
  end
  resources :axes, only: :show
  resource :leaves, only: :show
end
