# A routes file with Ruby's literal and statement syntax.
=begin
get "commented-out", to: "never#seen"
=end
Rails.application.routes.draw do
  get "single", to: 'quotes#single'
  get "escapes\"inside", to: "quotes#escaped"
  get 'single\'quote', to: "quotes#single_escaped"
  get "back\\slash", to: "quotes#backslash"
  get "hash#sign", to: "hash#sign"
  get %Q{percent-Q}, to: %Q[percent#upper]
  get %(percent-paren), to: %{percent#brace}
  get %w[w1 w2].first, to: "w#first"
  get :"quoted-symbol", controller: :"quoted"
  get :'single-symbol', controller: 'singles'
  get "interp/#{1 + 1}", to: "interp#show"
  get :"sym#{"bol"}", to: "interp#symbol"
  get "regex/:id", to: "regex#show", id: /\A[a-z]+\z/i
  get "regex-r/:id", to: "regex#r", id: %r{[a-z]+/[0-9]+}x
  get "regex-interp/:id", to: "regex#interp", id: /#{PATTERN}/
  get "numbers", to: "numbers#show", limit: 1_000, ratio: 1.5e3, hex: 0x1F, neg: -42, rational: 3r, big: 10**6
  get "booleans", to: "booleans#show", on: nil, enabled: true, disabled: false
  get "consts", to: ::TopLevel, alias: Foo::Bar
  get "heredoc", to: "heredoc#show", note: <<~NOTE
    A note
      indented
  NOTE
  get "squiggly", to: "heredoc#raw", note: <<-'RAW'
    #{not interpolated}
  RAW
  get "x".freeze, to: "frozen#show"
  get "concat" + "enated", to: "concat#show"
  get "continued" \
      "-string", to: "continued#show"
  get "semi", to: "semi#colon"; get "colon", to: "semi#other"
  get "chars", to: "chars#show", char: ?a
  get "xstring", to: `whoami`
  get "safe", to: config&.target
  get("shorthand", to:)
  get "rocket-symbol", :to => "rocket#symbol", "as" => "string_key"
  get "kwargs", **{ to: "kwargs#show" }
  get "splat-array", *["splat#array"]
  get "block-pass", to: "block#pass", &handler
  get "lambda-do", to: lambda do |env|
    [200, {}, []]
  end
  get "stabby-do", to: ->(env) do
    [200, {}, []]
  end
  get "nested-call", to: Routing.endpoint(:nested, version: Version.current)
  get "defined", to: "defined#show" if defined?(Defined)
  get "and-or", to: "and#or" if ENV["A"] and not ENV["B"] or ENV["C"]
  self.get "self-call", to: "self#call"
  @router.get "ivar", to: "ivar#call"
  router = self
  router.get "local", to: "local#call"
  routes = %i[one two]
  routes.each { |name| get name.to_s, to: "loop##{name}" }
  ENV["FLAG"] ||= "1"
  first, second = "a", "b"
  def helper_route(name)
    get name, to: "helpers##{name}"
  end
  helper_route "defined-method"
  class Constraint; end
  module Mod; end
  begin
    get "begin", to: "begin#show"
  rescue NameError
    nil
  end
  case ENV["MODE"]
  when "a" then get "case-a", to: "case#a"
  end
  while false
    get "while", to: "while#show"
  end
  until true
  end
  for x in []
  end
  loop { break }
  get("paren-close", to: "paren#close"
     )
  get(
    "paren-open",
    to: "paren#open",
  )
  get "tab	separated", to: "tab#show"
  get "after-comment", to: "comment#after" # trailing comment
  # get "commented", to: "commented#out"
end
__END__
get "after-end", to: "never#seen"
