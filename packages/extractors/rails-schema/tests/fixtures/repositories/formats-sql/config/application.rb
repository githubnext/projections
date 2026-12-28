module Shop
  class Application < Rails::Application
    config.active_record.schema_format = :sql # pg_dump
  end
end
