# Rules whose escapes and classes read differently in Ruby's regular expressions than in the Rust reader's: `\w`,
# `\d`, `\s` and `\b` by Unicode, POSIX classes by ASCII.
ActiveSupport::Inflector.inflections(:en) do |inflect|
  inflect.singular(/^caf\w+s$/, "coffee_shop")
  inflect.singular(/^[[:alpha:]]+airs$/, "pastry")
  inflect.singular(/^room\d+s$/, "numbered_room")
  inflect.singular(/\bnaïves$/, "naive")
end
