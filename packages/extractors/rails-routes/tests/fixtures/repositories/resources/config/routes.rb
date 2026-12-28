Rails.application.routes.draw do
  resources :photos
  resources :geese
  resources :sheep, only: %i[index show]
  resources :news
  resources :people, except: [:destroy, "edit"]
  resources :mice, :oxen, only: :index
  resources :media, only: []
  resources :analyses, only: :show
  resources :statuses, only: :index, as: :states
  resources :boxes, path: "crates", controller: "containers", param: :code
  resources :entries, module: :journal, only: %i[index new]
  resources :series, path_names: { new: "nouveau", edit: "modifier" }

  resource :geocoder
  resource :profile, only: %i[show update], as: :me
  resource :dashboard, controller: "home", only: :show do
    get :stats
    resources :widgets, only: :index
  end

  resources :magazines do
    resources :ads, shallow: true
    resource :cover, only: :show
    nested do
      get :popular
    end
    new do
      get :preview
    end
    member do
      get :print
      post :subscribe, as: :join
      get "related/:kind", action: :related
    end
    collection do
      get :latest
      get "by-year/:year", action: :by_year, as: :by_year
    end
    get :archive, on: :collection
    get :download, on: :member, format: :pdf
    get :draft, on: :new
    get :whatever, on: :everywhere
  end

  shallow do
    resources :posts do
      resources :comments do
        resources :votes, only: %i[index create]
      end
    end
  end

  resources :forums, shallow: true do
    resources :topics do
      resources :replies, only: %i[index show]
    end
    resource :rules, only: :show
  end

  scope shallow_path: "sekret", shallow_prefix: "sekret" do
    resources :articles, shallow: true do
      resources :notes
    end
  end

  resources :teams, only: [] do
    resources :members, only: :index, controller: "/people"
    root to: "teams#home"
  end

  resources :users, only: %i[index show], constraints: { id: /[A-Za-z0-9._-]+/ }, format: false
  resources :orgs, defaults: { format: :json }, only: :index
  resources :tickets, via: :post
  resources :drafts, except: :all
  resources :items, only: :none

  scope only: %i[index show] do
    resources :reports
    resources :charts, only: :index
  end

  scope except: :destroy do
    resources :labels
  end

  member do
    get :orphan
  end
  collection do
    get :orphans
  end
  resources(:wrapped, only: [:index])
  resources *%i[splatted]
  resources RESOURCE_NAME
  resources "quoted-name", only: :index
end
