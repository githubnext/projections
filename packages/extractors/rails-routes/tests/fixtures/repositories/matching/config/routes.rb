Rails.application.routes.draw do
  get "photos/search"
  get "/admin/photo-albums/list"
  get "about"
  get "photos/:id"
  get :index
  get "pages/:slug", to: "pages#show"
  get "faq", to: "pages#faq", as: "frequently_asked"
  get "help" => "pages#help"
  get "guide" => :guide, controller: :pages
  get "tour" => "tours"
  get "legal", controller: "pages", action: "legal"
  get "photos/:id/zoom", controller: :photos, action: :zoom, as: :zoom_photo
  get "photos(/:year(/:month))", to: "photos#archive"
  get "files/*path", to: "files#show", format: false
  get "files/*path.:ext", to: "files#show"
  get "download/:id", to: "downloads#show", format: true
  get "feed", to: "feeds#show", format: :rss
  get "trailing/", to: "trailing#show"
  get "/", to: "home#slash"
  get "explicit.:format", to: "explicit#show"
  get "already(.:format)", to: "already#show"
  get "anchor/:id", to: "anchor#show", anchor: false
  get "nameless", to: "nameless#show", as: nil
  get "falsy", to: "falsy#show", as: false
  get "duplicate", to: "duplicate#first"
  get "duplicate", to: "duplicate#second"
  get "duplicate-name", to: "duplicate#third", as: :duplicate
  get "2fa", to: "two_factor#show"
  get "with-dash/action-name"
  get "photos/:id", to: "photos#show", id: /\d+/, internal: true
  get "photos/:id", to: "photos#show", constraints: { id: /[A-Z]\d{5}/ }
  get "photos/:id", to: "photos#show", constraints: PhotoConstraint
  get "secure", to: "secure#show", constraints: { protocol: "https://", subdomain: "secure", foo: "bar" }
  get "pinned", to: "pinned#show", defaults: { pinned: true }, locale: "en"
  get "nothing"
  get controller: "nowhere"
  get to: "nowhere#at_all"
  post "events", to: "events#create"
  put "events/:id", to: "events#replace"
  patch "events/:id", to: "events#update"
  delete "events/:id", to: "events#destroy"
  options "events", to: "events#options"
  get "verbs", to: "verbs#index", via: :post
  match "any", to: "any#index", via: :all
  match "two", to: "two#index", via: [:get, :post]
  match "strings", to: "strings#index", via: %w[get put]
  match "rocket" => "rocket#index", :via => :get
  match "noverb", to: "noverb#index"
  match "photos/:id", to: "photos#show", via: :get, on: :member
  match ":controller(/:action(/:id))", via: :get
  get ":controller/:action"
  get "multi1", "multi2", to: "multi#show"
  get %w[arr1 arr2], to: "arr#show"
  get :symbol_action, to: "symbols#index"
  get :named, path: "named-path", controller: "named"
  get "to-symbol", to: :to_symbol, controller: "tos"
  get "rack", to: RackApp
  get "rack-new", to: RackApp.new(option: true)
  get "rack-proc", to: proc { |env| [200, {}, ["ok"]] }
  get "rack-lambda", to: ->(env) { [204, {}, []] }
  get "redirect", to: redirect("/elsewhere")
  get "redirect-status", to: redirect(path: "/elsewhere", status: 302)
  get "redirect-block", to: redirect { |params, request| "/to/#{request.host}" }
  get "redirect-do", to: redirect do |params, request|
    "/somewhere"
  end
  get "/hash-redirect" => redirect("/hash-target")
  get "computed", to: "#{CONTROLLER}#show"
  get "computed-key", COMPUTED_KEY => "x#y"
  get PATH_CONSTANT, to: "constant#show"
  get "splat", **options
  get "block", to: "block#show" do
    puts "ignored"
  end
  get("parens", to: "parens#show")
  get "multiline",
      to: "multi#line",
      as: :multiline
  get 'single-quoted', to: 'single#quoted'
  get %q(percent-q), to: %q(percent#q)
  get "esc\taped", to: "escaped#show"
  get "unicode/café", to: "unicode#show"
  get "emoji/🚀", to: "emoji#show"
  get "query", to: "query#show", constraints: { query: /[^\/]+/ }
end
