resources :posts, path: "p" do
  resources :comments, only: %i[create destroy]
end
