# Be sure to restart your server when you modify this file.

ActiveSupport::Inflector.inflections(:en) do |inflect|
  inflect.plural /^(ox)$/i, "\\1en"
  inflect.singular /^(ox)en/i, "\\1"
  inflect.irregular "person", "people"
  inflect.irregular "cactus", "cacti"
  inflect.uncountable %w( fish sheep )
  inflect.uncountable "equipment"
  inflect.acronym "API"
  inflect.human "legacy_col", "Column"
  inflect.clear :plurals if false
end
