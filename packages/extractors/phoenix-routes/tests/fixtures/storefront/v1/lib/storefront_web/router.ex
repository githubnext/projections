defmodule StorefrontWeb.Router do
  use StorefrontWeb, :router

  import StorefrontWeb.Accounts.Auth
  import Phoenix.LiveDashboard.Router

  @health_path "/healthz"

  pipeline :browser do
    plug :accepts, ["html"]
    plug :fetch_session
    plug :fetch_live_flash
    plug :put_root_layout, html: {StorefrontWeb.Layouts, :root}
    plug :protect_from_forgery
    plug :put_secure_browser_headers
    plug :fetch_current_customer
  end

  pipeline :api do
    plug :accepts, ["json"]
  end

  pipeline :require_customer do
    plug :require_authenticated_customer
  end

  pipeline :staff do
    plug StorefrontWeb.Plugs.RequireRole, role: :staff
  end

  scope "/", StorefrontWeb do
    pipe_through :browser

    get "/", PageController, :home
    get "/about", PageController, :about, as: :about
    resources "/products", ProductController, only: [:index, :show], param: "slug"
    get "/catalog", CatalogController, :index
  end

  scope "/account", StorefrontWeb.Accounts, as: :account do
    pipe_through [:browser, :require_customer]

    resources "/profile", ProfileController, singleton: true, except: [:delete]
    delete "/session", SessionController, :delete

    live_session :account, on_mount: [{StorefrontWeb.Accounts.Auth, :ensure_authenticated}] do
      live "/orders", OrderLive.Index, :index
      live "/orders/:id", OrderLive.Show, :show
    end
  end

  scope "/admin", StorefrontWeb.Admin, as: :admin do
    pipe_through [:browser, :staff]

    resources "/customers", CustomerController do
      resources "/notes", NoteController, only: [:index, :create, :delete]
      post "/impersonate", ImpersonationController, :create
    end

    resources "/orders", OrderController, except: [:new, :create, :delete]
  end

  scope "/api/v1", StorefrontWeb.API.V1, host: "api." do
    pipe_through :api

    resources "/orders", OrderController, only: [:index, :show, :create]
    match :*, "/ping", HealthController, :ping
  end

  scope "/webhooks", StorefrontWeb.Webhooks do
    pipe_through :api

    post "/payments", PaymentController, :receive
  end

  get @health_path, StorefrontWeb.HealthController, :show

  scope "/dev" do
    pipe_through :browser

    forward "/mailbox", Plug.Swoosh.MailboxPreview

    if Application.compile_env(:storefront, :dev_routes) do
      live_dashboard "/dashboard", metrics: StorefrontWeb.Telemetry
      get "/flags", StorefrontWeb.FlagController, :index
    end
  end
end
