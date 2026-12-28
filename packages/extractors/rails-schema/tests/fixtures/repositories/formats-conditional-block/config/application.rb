module Shop
  class Application < Rails::Application
    if ENV["USE_SQL"]
      config.active_record.schema_format = :sql
    end
  end
end
