module App
  class Application < Rails::Application
    config.api_only = ENV["API"] == "1"
  end
end
