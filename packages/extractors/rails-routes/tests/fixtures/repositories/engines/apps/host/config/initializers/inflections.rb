ActiveSupport::Inflector.inflections do |inflect|
  inflect.plural(/(quiz)$/i, '\1zes')
  inflect.singular(/(quiz)zes$/i, '\1')
  inflect.irregular("octopus", "octopi")
  inflect.uncountable("equipment", "media")
end
