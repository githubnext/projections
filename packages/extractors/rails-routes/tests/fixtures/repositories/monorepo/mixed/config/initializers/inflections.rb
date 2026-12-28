ActiveSupport::Inflector.inflections(:en) do |inflect|
  inflect.irregular "person", "people"
  inflect.uncountable %w[equipment]
  inflect.acronym "API"
end
