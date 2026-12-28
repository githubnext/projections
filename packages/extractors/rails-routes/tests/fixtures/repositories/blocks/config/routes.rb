Rails.application.routes.draw do
  with_options controller: "pages" do |pages|
    pages.get "terms", action: :terms
    pages.get "privacy", action: :privacy, controller: "legal"
    get "imprint", action: :imprint
    with_options action: :nested do |inner|
      inner.get "nested-alias"
      pages.get "outer-alias"
    end
    other.get "not-an-alias", action: :other
  end
  with_options only: :index do
    resources :listings
    resources :feeds, only: :show
  end
  with_options(constraints: { subdomain: "m" }) do |mobile|
    mobile.resources :apps, only: :index
  end
  with_options SHARED_OPTIONS do
    get "shared", to: "shared#show"
  end
  with_options as: :prefixed
  with_options do
    get "empty-options", to: "empty#show"
  end

  concern :sortable do
    get :sort, on: :collection
  end
  concern :searchable, Searchable.new(only: :index)
  concern :listable, only: :index do
    get :list, on: :collection
  end
  concern(:pinnable) { post :pin, on: :member }
  resources :boards, concerns: :sortable
  resources :cards, concerns: %i[sortable searchable]
  resources :lanes do
    concerns :sortable, :pinnable
  end
  concerns :sortable
  concerns [:pinnable]
  concerns :later
  concern :later do
    get "later", to: "later#show"
  end
  concerns :later

  if Rails.env.production?
    get "prod", to: "env#prod"
  elsif Rails.env.staging? || ENV["STAGING"]
    get "staging", to: "env#staging"
    unless ENV["NO_PREVIEW"]
      get "preview", to: "env#preview"
    end
  else
    get "dev", to: "env#dev"
  end

  unless Rails.env.test?
    get "not-test", to: "env#not_test"
  else
    get "test-only", to: "env#test_only"
  end

  if FeatureFlags.enabled?(:beta) then get "beta", to: "beta#show" end
  get "modifier", to: "env#modifier" if ENV["MODIFIER"] && !ENV["OFF"]
  resources :conditional, only: :index unless Rails.env.production?
  get "ternary", to: (Rails.env.production? ? "a#b" : "c#d")
  scope "flagged" do
    if Flag.on?(
      :multi_line_condition
    )
      get "multi", to: "flag#multi"
    end
  end

  draw :shared
  draw :shared
  draw :recursive
  draw :broken_name if false
  draw SOME_FILE
  draw "nested/deep"
end
