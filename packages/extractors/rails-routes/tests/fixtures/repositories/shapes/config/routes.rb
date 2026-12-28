# Routes drawn in other shapes than one draw block.
Rails.application.routes.draw do
  get "first", to: "shapes#first"
end

Rails.application.routes.draw do
  get "second", to: "shapes#second"
end

if ENV["EXTRA_ROUTES"]
  Rails.application.routes.draw do
    get "extra", to: "shapes#extra"
  end
else
  Rails.application.routes.append do
    get "fallback", to: "shapes#fallback"
  end
end

Rails.application.configure do
  routes.draw do
    get "configured", to: "shapes#configured"
  end
end

MyApp::Application.routes.draw do
  get "named-app", to: "shapes#named_app"
end

router = Rails.application.routes
router.draw do
  get "variable", to: "shapes#variable"
end

Rails.application.routes.draw { get "braces", to: "shapes#braces" }

Rails.application.routes.draw do
end

Rails.application.routes.redraw do
  get "redraw", to: "shapes#redraw"
end

Rails.application.routes.draw(&ROUTES)
