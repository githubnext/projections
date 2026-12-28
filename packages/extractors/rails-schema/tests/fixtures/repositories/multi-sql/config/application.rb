require_relative "boot"

module Shop
  class Application < Rails::Application
    config.load_defaults 7.1
    # config.active_record.schema_format = :ruby
    config.active_record.schema_format = :sql
    config.generators do |g|
      g.orm :active_record
    end
  end
end
