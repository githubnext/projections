module App
  class Application < Rails::Application
    if ENV["API"]
      config.api_only = true
    end
  end
end
