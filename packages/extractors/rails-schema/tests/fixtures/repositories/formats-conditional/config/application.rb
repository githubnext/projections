module Shop
  class Application < Rails::Application
    config.active_record.schema_format = :sql unless ENV["RUBY"]
  end
end
