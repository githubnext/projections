# frozen_string_literal: true

ActiveSupport::Inflector.inflections(:en) do |inflect|
  inflect.plural /^(quiz)$/i, '\1zes'
  inflect.singular(/^(quiz)zes$/i, "\\1")
  inflect.plural(/^(cact)us$/i, '\1i')
  inflect.singular "cacti", "cactus"
  inflect.irregular "octopus", "octopi"
  inflect.uncountable "equipment"
  inflect.uncountable %w[data]
  inflect.acronym "HTML"
  inflect.human "foo_bar", "Foo bar"
  inflect.clear :plurals
  inflect.irregular SINGULAR, PLURAL
  inflect.plural(/^(foo)$/i) { |word| word + "s" }
end

ActiveSupport::Inflector.inflections(:es) do |inflect|
  inflect.plural(/$/, "es")
end
