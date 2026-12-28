Blog::Engine.routes.draw do
  draw(:posts)
  draw "feeds"
  get "archive/:year(/:month)", to: "archive#show", as: :archive, year: /\d{4}/, month: /\d{2}/
end
