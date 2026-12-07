defmodule MarketWeb.Router do
  use Phoenix.Router

  pipeline :api do
    plug :accepts, ["json"]
  end

  scope "/api", MarketWeb do
    pipe_through :api
    get "/stalls", StallController, :index
    get "/stalls/:id", StallController, :show
  end
end
