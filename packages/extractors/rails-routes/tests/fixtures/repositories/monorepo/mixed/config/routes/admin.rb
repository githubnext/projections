namespace :admin do
  resources :audits, only: %i[index show]
  draw :admin
end
