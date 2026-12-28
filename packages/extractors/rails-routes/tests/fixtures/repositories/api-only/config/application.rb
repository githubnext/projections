module Blog
  class Application < Rails::Application
    config.load_defaults 7.1
    config.api_only = true # Only JSON
  end
end
