Rails.application.routes.draw do
  get "doc", to: "doc#show", note: <<~NOTE
    never closed
end
