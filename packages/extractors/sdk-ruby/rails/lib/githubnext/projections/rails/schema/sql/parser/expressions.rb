# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # Expressions, by precedence, as sqlparser reads them in each dialect.
            module Expressions
              # Each dialect's precedences, as sqlparser's `prec_value` gives them.
              PRECEDENCE = {
                default: {period: 100, double_colon: 50, at_tz: 41, mul_div: 40, plus_minus: 30, xor: 24,
                          ampersand: 23, caret: 22, pipe: 21, colon: 21, pg_other: 21, between: 20, eq: 20, like: 19,
                          is: 17, unary_not: 15, and: 10, or: 5},
                postgres: {period: 200, double_colon: 140, at_tz: 110, mul_div: 90, plus_minus: 80, xor: 75,
                           ampersand: 70, caret: 100, pipe: 70, colon: 70, pg_other: 70, between: 60, eq: 50,
                           like: 60, is: 40, unary_not: 30, and: 20, or: 10},
                sqlite: {period: 100, double_colon: 50, at_tz: 41, mul_div: 40, plus_minus: 30, xor: 25,
                         ampersand: 24, caret: 23, pipe: 22, colon: 22, pg_other: 22, between: 20, eq: 20, like: 19,
                         is: 17, unary_not: 15, and: 10, or: 5}
              }.freeze

              # PostgreSQL's `COLLATE`, which binds tighter than its other operators.
              POSTGRES_COLLATE = 120
              # PostgreSQL's `[`, which binds tighter still.
              POSTGRES_BRACKET = 130
              # SQLite's comparisons, which bind tighter than its equality.
              SQLITE_COMPARISON = 21

              # The tokens of a binary operator, and how it is written.
              BINARY = {
                spaceship: "<=>", double_eq: "=", assignment: ":=", eq: "=", neq: "<>", gt: ">", gt_eq: ">=", lt: "<",
                lt_eq: "<=", plus: "+", minus: "-", mul: "*", mod: "%", concat: "||", pipe: "|", ampersand: "&",
                div: "/", shift_left: "<<", shift_right: ">>", tilde: "~", arrow: "->", long_arrow: "->>",
                hash_arrow: "#>", hash_long_arrow: "#>>", at_arrow: "@>", arrow_at: "<@", hash_minus: "#-",
                at_question: "@?", question_and: "?&", question_pipe: "?|", caret: "^", at_at: "@@", question: "?"
              }.freeze

              # The operators `ANY`, `ALL` and `SOME` may follow.
              QUANTIFIABLE = ["=", "<>", ">", "<", ">=", "<=", "~", "~*", "!~", "!~*", "~~", "~~*", "!~~", "!~~*"].freeze

              # Tokens a comparison is made of, which `BETWEEN`'s low bound may end with in PostgreSQL.
              COMPARISONS = %i[eq double_eq neq lt lt_eq gt gt_eq spaceship].freeze

              # Literal tokens, and the kind of value each is.
              LITERALS = {
                number: :number, string: :string, double_string: :double_string, dollar: :dollar,
                byte_string: :byte_string, byte_string_double: :byte_string_double, national: :national, hex: :hex,
                escaped: :escaped, unicode: :unicode
              }.freeze

              # The date and time fields `EXTRACT` and `INTERVAL` name.
              DATE_TIME_FIELDS = %w[
                YEAR YEARS MONTH MONTHS WEEK WEEKS DAY DAYOFWEEK DAYOFYEAR DAYS DATE DATETIME HOUR HOURS MINUTE MINUTES
                SECOND SECONDS CENTURY DECADE DOY DOW EPOCH ISODOW ISOYEAR ISOWEEK JULIAN MICROSECOND MICROSECONDS
                MILLENIUM MILLENNIUM MILLISECOND MILLISECONDS NANOSECOND NANOSECONDS QUARTER TIME TIMEZONE
                TIMEZONE_ABBR TIMEZONE_HOUR TIMEZONE_MINUTE TIMEZONE_REGION
              ].freeze

              # PostgreSQL's geometric types, whose literals are typed strings: `point '(1,2)'`.
              GEOMETRIC = %w[CIRCLE BOX PATH LINE LSEG POINT POLYGON].freeze

              # Keywords that can't name a column where an expression starts.
              RESERVED_FOR_IDENTIFIER = %w[EXISTS INTERVAL STRUCT TRIM].freeze

              def expr = subexpr(0)

              def precedence(name)
                table = if dialect.postgres? then :postgres
                        elsif dialect.sqlite? then :sqlite
                        else :default
                        end
                PRECEDENCE[table].fetch(name)
              end

              def subexpr(minimum)
                expression = compound(prefix)
                if !@column_definition && keyword("COLLATE")
                  expression = Ast::Collate.new(expr: expression, collation: object_name)
                end
                loop do
                  following = next_precedence
                  break if minimum >= following || peek_is?(:period)

                  expression = infix(expression, following)
                end
                expression
              end

              def next_precedence
                token = peek
                return 0 if token.nil?

                dialect_precedence(token) || default_precedence(token)
              end

              # PostgreSQL's operators of its own, SQLite's bitwise and comparison operators and MySQL's `&&`.
              def dialect_precedence(token)
                if dialect.postgres?
                  return POSTGRES_COLLATE if token.keyword == "COLLATE" && !@column_definition
                  return POSTGRES_BRACKET if token.type == :lbracket
                  if %i[arrow long_arrow hash_arrow hash_long_arrow at_arrow arrow_at hash_minus at_question at_at
                        question question_and question_pipe exclamation overlap caret_at concat sharp shift_right
                        shift_left operator].include?(token.type)
                    return precedence(:pg_other)
                  end
                  return 0 if %i[colon assignment].include?(token.type)
                elsif dialect.sqlite?
                  return precedence(:ampersand) if %i[ampersand pipe shift_left shift_right].include?(token.type)
                  return SQLITE_COMPARISON if %i[lt lt_eq gt gt_eq].include?(token.type)
                  return 0 if token.type == :colon
                elsif token.type == :overlap
                  return precedence(:and)
                end
                nil
              end

              def default_precedence(token)
                word = word_precedence(token)
                return word if word

                case token.type
                when :period then precedence(:period)
                when :assignment, :eq, :lt, :lt_eq, :neq, :gt, :gt_eq, :double_eq, :tilde, :regex, :spaceship
                  precedence(:eq)
                when :pipe, :overlap, :geometric, :at_sign, :question_pipe then precedence(:pipe)
                when :caret, :sharp, :shift_right, :shift_left then precedence(:caret)
                when :ampersand then precedence(:ampersand)
                when :plus, :minus then precedence(:plus_minus)
                when :mul, :div, :mod, :concat then precedence(:mul_div)
                when :double_colon, :exclamation, :lbracket, :caret_at then precedence(:double_colon)
                when :colon then %i[string number].include?(peek(1)&.type) ? 0 : precedence(:colon)
                when :arrow, :long_arrow, :hash_arrow, :hash_long_arrow, :at_arrow, :arrow_at, :hash_minus,
                     :at_question, :at_at, :question, :question_and, :operator
                  precedence(:pg_other)
                else 0
                end
              end

              def word_precedence(token)
                return nil unless token.word?

                case token.keyword
                when "OR" then precedence(:or)
                when "AND" then precedence(:and)
                when "XOR" then precedence(:xor)
                when "AT" then peek_keyword?("TIME", 1) && peek_keyword?("ZONE", 2) ? precedence(:at_tz) : 0
                when "NOT" then not_precedence
                when "NOTNULL" then dialect.mysql? ? 0 : precedence(:is)
                when "IS" then precedence(:is)
                when "IN", "BETWEEN", "OVERLAPS", "OPERATOR" then precedence(:between)
                when "LIKE", "ILIKE", "RLIKE", "REGEXP", "MATCH", "GLOB", "SIMILAR", "MEMBER" then precedence(:like)
                when "DIV" then precedence(:mul_div)
                else 0
                end
              end

              def not_precedence
                following = peek(1)&.keyword
                if %w[IN BETWEEN].include?(following) then precedence(:between)
                elsif %w[LIKE ILIKE RLIKE REGEXP MATCH GLOB SIMILAR MEMBER].include?(following) then precedence(:like)
                elsif following == "NULL" && !@column_definition then precedence(:is)
                else 0
                end
              end

              def prefix
                start = @index
                typed = maybe { typed_string }
                return typed if typed

                @index = start
                token = advance
                fail!("expected an expression") if token.nil?

                case token.type
                when :word then word_prefix(token)
                when :lbracket then array_literal(false)
                when :minus, :plus then Ast::UnaryOp.new(op: token.value, expr: subexpr(precedence(:mul_div)))
                when :double_exclamation, :square_root, :cube_root, :at_sign
                  fail! unless dialect.postgres?

                  Ast::UnaryOp.new(op: token.value, expr: subexpr(precedence(:plus_minus)))
                when :tilde then Ast::UnaryOp.new(op: "~", expr: subexpr(precedence(:plus_minus)))
                when :escaped
                  fail! unless dialect.postgres?

                  @index -= 1
                  Ast::Literal.new(value: value)
                when *LITERALS.keys, :placeholder
                  @index -= 1
                  Ast::Literal.new(value: value)
                when :lparen then parenthesized
                else fail!("expected an expression")
                end
              end

              # A literal of a type: `DATE '2020-01-01'`, `INTERVAL '1 day'`, MySQL's `BINARY x`.
              def typed_string
                type = data_type
                case type.kind
                when :interval then interval
                when :custom then fail!
                when :binary
                  return Ast::TypedString.new(data_type: type, value: value) unless dialect.mysql?

                  Ast::Cast.new(kind: :cast, expr: expr, data_type: Ast::DataType.new(text: "BINARY", kind: :binary,
                                                                                      name: nil, element: nil))
                else Ast::TypedString.new(data_type: type, value: value)
                end
              end

              def parenthesized
                if subquery_start?
                  query = self.query
                  expect(:rparen)
                  return Ast::Subquery.new(query:)
                end
                expressions = with_column_definition(false) { comma_separated { expr } }
                expect(:rparen)
                expressions.length == 1 ? Ast::Nested.new(expr: expressions.first) : Ast::Tuple.new(exprs: expressions)
              end

              def subquery_start?
                %w[SELECT WITH].include?(peek&.keyword)
              end

              def word_prefix(token)
                start = @index
                begin
                  reserved = reserved_prefix(token)
                rescue Error
                  raise if reserved_for_identifier?(token.keyword)

                  @index = start
                  unreserved = maybe { unreserved_prefix(token) }
                  return unreserved if unreserved

                  raise
                end
                return reserved if reserved

                @index = start
                unreserved_prefix(token)
              end

              # Whether a keyword that fails to start an expression can't be a name instead: PostgreSQL's `interval`
              # can.
              def reserved_for_identifier?(word)
                RESERVED_FOR_IDENTIFIER.include?(word) && !(dialect.postgres? && word == "INTERVAL")
              end

              def name_of(token) = Ast::ObjectName.new(parts: [ident(token)])

              def reserved_prefix(token)
                case token.keyword
                when "TRUE", "FALSE", "NULL"
                  @index -= 1
                  Ast::Literal.new(value: value)
                when "CURRENT_CATALOG", "CURRENT_USER", "SESSION_USER", "USER"
                  return nil unless dialect.postgres?

                  Ast::Function.new(name: name_of(token), arguments: nil, suffix: "")
                when "CURRENT_TIMESTAMP", "CURRENT_TIME", "CURRENT_DATE", "LOCALTIME", "LOCALTIMESTAMP"
                  arguments = consume(:lparen) ? function_arguments : nil
                  Ast::Function.new(name: name_of(token), arguments:, suffix: "")
                when "CASE" then case_expression
                when "CAST" then cast(:cast)
                when "TRY_CAST" then cast(:try_cast)
                when "SAFE_CAST" then cast(:safe_cast)
                when "EXISTS" then exists(false)
                when "EXTRACT" then extract
                when "CEIL", "FLOOR" then ceil_floor(token.keyword)
                when "POSITION" then peek_is?(:lparen) ? position : nil
                when "SUBSTR", "SUBSTRING" then substring(token.keyword)
                when "TRIM" then trim
                when "INTERVAL" then interval
                when "ARRAY" then array_prefix(token)
                when "NOT" then not_expression
                when *GEOMETRIC
                  return nil unless dialect.postgres?

                  type = Ast::DataType.new(text: token.keyword.downcase, kind: :known, name: nil, element: nil)
                  Ast::TypedString.new(data_type: type, value: value)
                end
              end

              def array_prefix(token)
                if consume(:lbracket)
                  array_literal(true)
                elsif consume(:lparen)
                  query = self.query
                  expect(:rparen)
                  Ast::Function.new(name: name_of(token), arguments: query.text, suffix: "")
                end
              end

              def unreserved_prefix(token)
                if peek_is?(:lparen)
                  function(name_of(token))
                elsif %i[string double_string hex].include?(peek&.type) && token.value.start_with?("_")
                  Ast::Written.new(text: "#{ident(token)} #{introduced_string}")
                else
                  Ast::Identifier.new(ident: ident(token))
                end
              end

              # MySQL's string after a character set: `_utf8mb4'text'`.
              def introduced_string
                token = advance
                case token.type
                when :string, :double_string
                  Ast::Value.new(kind: token.type, value: concatenated(token.value), extra: nil)
                else Ast::Value.new(kind: :hex, value: token.value, extra: nil)
                end
              end

              # A literal value.
              def value
                token = advance
                fail!("expected a value") if token.nil?

                case token.type
                when :word then word_value(token)
                when :number
                  fail!("invalid number") unless number?(token.value)

                  Ast::Value.new(kind: :number, value: token.value, extra: token.extra)
                when :string, :double_string
                  Ast::Value.new(kind: token.type, value: concatenated(token.value), extra: nil)
                when :dollar then Ast::Value.new(kind: :dollar, value: token.value, extra: token.extra)
                when *LITERALS.keys then Ast::Value.new(kind: LITERALS[token.type], value: token.value, extra: nil)
                when :placeholder then Ast::Value.new(kind: :placeholder, value: token.value, extra: nil)
                else fail!("expected a value")
                end
              end

              # Whether a number token is a number sqlparser reads: digits, with a fraction and an exponent.
              def number?(text) = !text.include?("_") || text.match?(/\A[0-9_.eE+-]+\z/)

              def word_value(token)
                case token.keyword
                when "TRUE" then Ast::Value.new(kind: :boolean, value: true, extra: nil)
                when "FALSE" then Ast::Value.new(kind: :boolean, value: false, extra: nil)
                when "NULL" then Ast::Value.new(kind: :null, value: nil, extra: nil)
                else
                  fail!("expected a concrete value") unless ['"', "'"].include?(token.quote)

                  Ast::Value.new(kind: token.quote == '"' ? :double_string : :string, value: token.value, extra: nil)
                end
              end

              # MySQL's adjacent string literals, read as one.
              def concatenated(text)
                return text unless dialect.mysql?

                text = text.dup
                text << advance.value while %i[string double_string].include?(peek&.type)
                text
              end

              def array_literal(named)
                elements = comma_separated0(:rbracket) { expr }
                expect(:rbracket)
                Ast::ArrayLiteral.new(elements:, named:)
              end

              def case_expression
                operand = nil
                unless keyword("WHEN")
                  operand = expr
                  expect_keyword("WHEN")
                end
                conditions = []
                loop do
                  condition = expr
                  expect_keyword("THEN")
                  conditions << [condition, expr]
                  break unless keyword("WHEN")
                end
                otherwise = keyword("ELSE") ? expr : nil
                expect_keyword("END")
                Ast::Case.new(operand:, conditions:, otherwise:)
              end

              def cast(kind)
                expect(:lparen)
                inner = expr
                expect_keyword("AS")
                type = if dialect.sqlite? && peek_is?(:rparen)
                         Ast::DataType.new(text: "", kind: :known, name: nil, element: nil)
                       else
                         data_type
                       end
                expect(:rparen)
                Ast::Cast.new(kind:, expr: inner, data_type: type)
              end

              def exists(negated)
                expect(:lparen)
                query = self.query
                expect(:rparen)
                Ast::Exists.new(negated:, query:)
              end

              def not_expression
                return exists(true) if keyword("EXISTS")

                Ast::UnaryOp.new(op: "NOT", expr: subexpr(precedence(:unary_not)))
              end

              def date_time_field
                token = advance
                fail!("expected date/time field") if token.nil?
                return token.keyword if token.word? && DATE_TIME_FIELDS.include?(token.keyword)
                fail!("expected date/time field") unless dialect.postgres? && (token.word? || token.type == :string)

                @index -= 1
                identifier.to_s
              end

              def extract
                expect(:lparen)
                field = date_time_field
                expect_keyword("FROM")
                inner = expr
                expect(:rparen)
                Ast::Written.new(text: "EXTRACT(#{field} FROM #{inner})")
              end

              def ceil_floor(name)
                expect(:lparen)
                inner = expr
                suffix = if keyword("TO") then " TO #{date_time_field}"
                         elsif consume(:comma) then ", #{value}"
                         else ""
                         end
                expect(:rparen)
                Ast::Written.new(text: "#{name}(#{inner}#{suffix})")
              end

              def position
                expect(:lparen)
                needle = subexpr(precedence(:between))
                expect_keyword("IN")
                haystack = expr
                expect(:rparen)
                Ast::Written.new(text: "POSITION(#{needle} IN #{haystack})")
              end

              def substring(name)
                expect(:lparen)
                text = +"#{name}(#{expr}"
                special = false
                if keyword("FROM")
                  text << " FROM #{expr}"
                elsif consume(:comma)
                  special = true
                  text << ", #{expr}"
                end
                if keyword("FOR")
                  text << (special ? ", #{expr}" : " FOR #{expr}")
                elsif consume(:comma)
                  text << (special ? ", #{expr}" : " FOR #{expr}")
                end
                expect(:rparen)
                Ast::Written.new(text: text << ")")
              end

              def trim
                expect(:lparen)
                where = one_of("BOTH", "LEADING", "TRAILING")
                text = +"TRIM("
                text << "#{where} " if where
                comma = dialect.postgres? || dialect.sqlite?
                if comma && keyword("FROM")
                  text << expr.to_s
                  text << ", #{Ast.comma(comma_separated { expr })}" if consume(:comma)
                else
                  inner = expr
                  if keyword("FROM")
                    text << "#{inner} FROM #{expr}"
                  elsif comma && consume(:comma)
                    text << "#{inner}, #{Ast.comma(comma_separated { expr })}"
                  else
                    text << inner.to_s
                  end
                end
                expect(:rparen)
                Ast::Written.new(text: text << ")")
              end

              def interval
                inner = dialect.mysql? ? expr : prefix
                text = +"INTERVAL #{inner}"
                field = peek&.word? && DATE_TIME_FIELDS.include?(peek.keyword) ? date_time_field : nil
                fail!("INTERVAL requires a unit after the literal value") if field.nil? && dialect.mysql?
                return Ast::Written.new(text:) unless field

                text << " #{field}"
                if field == "SECOND"
                  if consume(:lparen)
                    leading = literal_uint
                    fractional = consume(:comma) ? literal_uint : nil
                    expect(:rparen)
                    text << (fractional ? " (#{leading}, #{fractional})" : " (#{leading})")
                  end
                else
                  leading = optional_precision
                  text << " (#{leading})" if leading
                  if keyword("TO")
                    last = date_time_field
                    text << " TO #{last}"
                    fractional = last == "SECOND" ? optional_precision : nil
                    text << " (#{fractional})" if fractional
                  end
                end
                Ast::Written.new(text:)
              end

              # The `[...]` after an expression: an index or a slice.
              def subscripts
                written = +""
                while consume(:lbracket)
                  lower = consume(:colon) ? nil : subexpr(precedence(:colon))
                  if consume(:rbracket)
                    written << (lower ? "[#{lower}]" : "[:]")
                    next
                  end
                  expect(:colon) if lower
                  if consume(:rbracket)
                    written << "[#{lower}:]"
                    next
                  end
                  upper = subexpr(precedence(:colon))
                  expect(:rbracket)
                  written << "[#{lower}:#{upper}]"
                end
                written
              end

              # The expression `root` starts, with what follows it: `.field`, `[1]`, `.*`.
              def compound(root)
                chain = []
                wildcard = false
                loop do
                  if consume(:period)
                    following = peek
                    case following&.type
                    when :mul
                      if dialect.postgres?
                        advance
                        wildcard = true
                      else
                        @index -= 1
                      end
                      break
                    when :string, :placeholder
                      advance
                      quote = following.type == :string ? "'" : nil
                      part = Ast::Ident.new(value: following.value, quote:, line: following.line)
                      chain << Ast::Identifier.new(ident: part)
                    else chain.concat(dotted_field)
                    end
                  elsif peek_is?(:lbracket)
                    chain << Ast::Written.new(text: subscripts)
                  else
                    break
                  end
                end
                build_compound(root, chain, wildcard)
              end

              def dotted_field
                word_field = peek&.word? && !peek_is?(:lparen, 1)
                field = unless word_field
                          maybe do
                            found = prefix
                            fail! unless [Ast::Identifier, Ast::CompoundIdentifier, Ast::Literal,
                                          Ast::Function].any? { |kind| found.is_a?(kind) }
                            found
                          end
                        end
                case field
                when Ast::CompoundIdentifier then field.idents.map { |part| Ast::Identifier.new(ident: part) }
                when nil
                  name = identifier
                  [peek_is?(:lparen) ? function(Ast::ObjectName.new(parts: [name])) : Ast::Identifier.new(ident: name)]
                else [field]
                end
              end

              def build_compound(root, chain, wildcard)
                identifiers = ->(items) { items.all?(Ast::Identifier) }
                if wildcard
                  fail!("expected an identifier before .*") unless identifiers.call([root, *chain])

                  return Ast::Wildcard.new(prefix: Ast::ObjectName.new(parts: [root, *chain].map(&:ident)))
                end
                return root if chain.empty?
                if identifiers.call([root, *chain])
                  return Ast::CompoundIdentifier.new(idents: [root, *chain].map(&:ident))
                end

                if root.is_a?(Ast::Identifier) && chain.last.is_a?(Ast::Function) && identifiers.call(chain[...-1])
                  function = chain.last
                  name = Ast::ObjectName.new(parts: [root.ident, *chain[...-1].map(&:ident), *function.name.parts])
                  return Ast::Function.new(name:, arguments: function.arguments, suffix: function.suffix)
                end

                text = +root.to_s
                chain.each do |item|
                  text << (item.is_a?(Ast::Written) && item.text.start_with?("[") ? item.text : ".#{item}")
                end
                Ast::Written.new(text:)
              end

              def infix(left, minimum)
                if dialect.mysql? && keyword("DIV")
                  return Ast::BinaryOp.new(left:, op: "DIV", right: subexpr(minimum))
                end
                if dialect.sqlite?
                  operator = one_of("REGEXP", "MATCH", "GLOB")
                  return Ast::BinaryOp.new(left:, op: operator, right: subexpr(minimum)) if operator
                end

                token = advance
                operator = binary_operator(token)
                return binary(left, operator, minimum) if operator

                if token.word? then word_infix(left, token, minimum)
                elsif token.type == :double_colon then Ast::Cast.new(kind: :double_colon, expr: left, data_type: data_type)
                elsif token.type == :exclamation && dialect.postgres? then Ast::UnaryOp.new(op: "postfix!", expr: left)
                else fail!("no infix parser")
                end
              end

              def binary_operator(token)
                case token.type
                when :sharp, :caret_at, :geometric, :at_sign
                  return nil unless dialect.postgres?

                  token.type == :sharp ? "#" : token.value
                when :overlap
                  if dialect.postgres? then "&&"
                  elsif dialect.mysql? then "AND"
                  end
                when :regex, :operator then token.value
                when :word then word_operator(token)
                else BINARY[token.type]
                end
              end

              def word_operator(token)
                case token.keyword
                when "AND", "OR", "XOR", "OVERLAPS" then token.keyword
                when "OPERATOR" then dialect.postgres? ? "OPERATOR(#{operator_parts.join('.')})" : nil
                end
              end

              # PostgreSQL's `OPERATOR(pg_catalog.~)`: the parts of its name.
              def operator_parts
                expect(:lparen)
                fail!("expected operator name") if peek_is?(:rparen)
                parts = []
                loop do
                  token = advance
                  fail! if token.nil?
                  parts << (token.word? ? ident(token).to_s : token.value.to_s)
                  break unless consume(:period)
                end
                expect(:rparen)
                parts
              end

              def binary(left, operator, minimum)
                quantifier = one_of("ANY", "ALL", "SOME")
                return Ast::BinaryOp.new(left:, op: operator, right: subexpr(minimum)) unless quantifier

                expect(:lparen)
                right = if subquery_start?
                          @index -= 1
                          subexpr(minimum)
                        else
                          inner = subexpr(minimum)
                          expect(:rparen)
                          inner
                        end
                fail!("expected a comparison operator") unless QUANTIFIABLE.include?(operator)

                Ast::Quantified.new(left:, op: operator, quantifier:, right:)
              end

              def word_infix(left, token, minimum)
                case token.keyword
                when "IS" then is(left, minimum)
                when "AT"
                  expect_keywords("TIME", "ZONE")
                  Ast::AtTimeZone.new(timestamp: left, zone: subexpr(minimum))
                when "NOT", "IN", "BETWEEN", "LIKE", "ILIKE", "SIMILAR", "REGEXP", "RLIKE"
                  @index -= 1
                  predicate(left)
                when "NOTNULL"
                  fail! if dialect.mysql?

                  Ast::Is.new(expr: left, words: "IS NOT NULL")
                when "COLLATE" then Ast::Collate.new(expr: left, collation: object_name)
                else fail!("no infix parser")
                end
              end

              # The words `IS` may be followed by, and how the predicate is written.
              IS_WORDS = [["NULL"], %w[NOT NULL], ["TRUE"], %w[NOT TRUE], ["FALSE"], %w[NOT FALSE]].freeze

              def is(left, minimum)
                IS_WORDS.each do |words|
                  return Ast::Is.new(expr: left, words: "IS #{words.join(' ')}") if keywords(*words)
                end
                if keywords("DISTINCT", "FROM")
                  return Ast::IsDistinct.new(left:, negated: false, right: subexpr(minimum))
                end
                if keywords("NOT", "DISTINCT", "FROM")
                  return Ast::IsDistinct.new(left:, negated: true, right: subexpr(minimum))
                end
                if dialect.sqlite?
                  operator = keyword("NOT") ? "IS NOT" : "IS"
                  return Ast::BinaryOp.new(left:, op: operator, right: subexpr(precedence(:eq)))
                end
                return Ast::Is.new(expr: left, words: "IS UNKNOWN") if keyword("UNKNOWN")
                return Ast::Is.new(expr: left, words: "IS NOT UNKNOWN") if keywords("NOT", "UNKNOWN")

                fail!("expected NULL, TRUE, FALSE or DISTINCT after IS")
              end

              def predicate(left)
                negated = keyword("NOT")
                regexp = keyword("REGEXP")
                rlike = keyword("RLIKE")
                null = @column_definition ? false : keyword("NULL")
                if regexp || rlike
                  return Ast::RLike.new(expr: left, negated:, regexp:, pattern: subexpr(precedence(:like)))
                end
                return Ast::Is.new(expr: left, words: "IS NOT NULL") if negated && null
                return in_list(left, negated) if keyword("IN")
                return between(left, negated) if keyword("BETWEEN")

                like(left, negated)
              end

              def like(left, negated)
                operator = if keyword("LIKE") then "LIKE"
                           elsif keyword("ILIKE") then "ILIKE"
                           elsif keywords("SIMILAR", "TO") then "SIMILAR TO"
                           end
                fail!("expected IN or BETWEEN after NOT") unless operator

                any = operator == "SIMILAR TO" ? false : keyword("ANY")
                pattern = subexpr(precedence(:like))
                escape = keyword("ESCAPE") ? subexpr(precedence(:like)) : nil
                Ast::Like.new(expr: left, negated:, operator:, any:, pattern:, escape:)
              end

              def in_list(left, negated)
                expect(:lparen)
                start = @index
                query = maybe { self.query }
                if query
                  return Ast::In.new(expr: left, negated:, list: nil, subquery: query) if consume(:rparen)

                  @index = start
                end
                list = dialect.sqlite? ? comma_separated0(:rparen) { expr } : comma_separated { expr }
                expect(:rparen)
                Ast::In.new(expr: left, negated:, list:, subquery: nil)
              end

              def between(left, negated)
                low = subexpr(precedence(:between))
                low = infix(low, precedence(:between)) if dialect.postgres? && COMPARISONS.include?(peek&.type)
                expect_keyword("AND")
                high = subexpr(precedence(:between))
                Ast::Between.new(expr: left, negated:, low:, high:)
              end

              # A call of the function `name`, after its name.
              def function(name)
                expect(:lparen)
                arguments = function_arguments
                suffix = +""
                if keywords("WITHIN", "GROUP")
                  expect(:lparen)
                  expect_keywords("ORDER", "BY")
                  suffix << " WITHIN GROUP (ORDER BY #{Ast.comma(comma_separated { order_by_expression })})"
                  expect(:rparen)
                end
                if !dialect.mysql? && keyword("FILTER") && consume(:lparen) && keyword("WHERE")
                  suffix << " FILTER (WHERE #{expr})"
                  expect(:rparen)
                end
                if keyword("OVER")
                  suffix << (consume(:lparen) ? " OVER (#{window_spec})" : " OVER #{identifier}")
                end
                Ast::Function.new(name:, arguments:, suffix:)
              end

              # A function's arguments, after its `(`, through its `)`, as written back.
              def function_arguments
                return "" if consume(:rparen)

                treatment = one_of("ALL", "DISTINCT")
                fail!("Cannot specify both ALL and DISTINCT") if treatment == "ALL" && keyword("DISTINCT")
                arguments = if treatment != "DISTINCT" && dialect.sqlite? && peek_keywords?("ORDER", "BY")
                              []
                            else
                              comma_separated { function_argument }
                            end
                clauses = function_clauses
                expect(:rparen)
                text = +""
                text << "#{treatment} " if treatment
                text << arguments.join(", ")
                unless clauses.empty?
                  text << " " unless arguments.empty?
                  text << clauses.join(" ")
                end
                text
              end

              def function_clauses
                clauses = []
                clauses << "WHERE #{expr}" if keyword("WHERE")
                if keywords("ORDER", "BY")
                  clauses << "ORDER BY #{Ast.comma(comma_separated { order_by_expression })}"
                end
                clauses << "LIMIT #{expr}" if keyword("LIMIT")
                clauses << "SEPARATOR #{value}" if dialect.mysql? && keyword("SEPARATOR")
                clauses
              end

              def function_argument
                if dialect.postgres?
                  argument = wildcard_expression
                  unless argument.is_a?(Ast::Wildcard)
                    operator = named_argument_operator
                    return "#{argument} #{operator} #{wildcard_expression}" if operator
                  end
                  return argument.to_s
                end
                named = maybe do
                  name = identifier
                  operator = named_argument_operator
                  fail! unless operator
                  "#{name} #{operator} #{wildcard_expression}"
                end
                named || wildcard_expression.to_s
              end

              def named_argument_operator
                case peek&.type
                when :rarrow then advance && "=>"
                when :assignment, :colon then dialect.postgres? ? advance.value : nil
                end
              end

              # `*`, `t.*`, or an expression.
              def wildcard_expression
                start = @index
                token = advance
                case token&.type
                when :word, :string
                  found = peek_is?(:period) ? qualified_wildcard(token) : nil
                  return found if found
                when :mul then return Ast::Wildcard.new(prefix: nil)
                when :lparen
                  if peek_is?(:mul) && peek_is?(:rparen, 1)
                    advance
                    advance
                    return Ast::Wildcard.new(prefix: nil)
                  end
                end
                @index = start
                expr
              end

              def qualified_wildcard(token)
                parts = [token.word? ? ident(token) : Ast::Ident.new(value: token.value, quote: "'", line: token.line)]
                while consume(:period)
                  part = advance
                  case part&.type
                  when :word then parts << ident(part)
                  when :string then parts << Ast::Ident.new(value: part.value, quote: "'", line: part.line)
                  when :placeholder then parts << Ast::Ident.new(value: part.value, quote: nil, line: part.line)
                  when :mul then return Ast::Wildcard.new(prefix: Ast::ObjectName.new(parts:))
                  else fail!("expected an identifier or a '*' after '.'")
                  end
                end
                nil
              end

              def window_spec
                parts = []
                if peek&.word? && !%w[PARTITION ORDER ROWS RANGE GROUPS].include?(peek.keyword)
                  name = optional_identifier
                  parts << name.to_s if name
                end
                parts << "PARTITION BY #{Ast.comma(comma_separated { expr })}" if keywords("PARTITION", "BY")
                parts << "ORDER BY #{Ast.comma(comma_separated { order_by_expression })}" if keywords("ORDER", "BY")
                unless consume(:rparen)
                  parts << window_frame
                  expect(:rparen)
                end
                parts.join(" ")
              end

              def window_frame
                units = one_of("ROWS", "RANGE", "GROUPS")
                fail!("expected ROWS, RANGE or GROUPS") unless units
                return "#{units} #{frame_bound}" unless keyword("BETWEEN")

                start = frame_bound
                expect_keyword("AND")
                "#{units} BETWEEN #{start} AND #{frame_bound}"
              end

              def frame_bound
                return "CURRENT ROW" if keywords("CURRENT", "ROW")

                amount = if keyword("UNBOUNDED") then nil
                         elsif %i[string number].include?(peek&.type) then value
                         else expr
                         end
                direction = one_of("PRECEDING", "FOLLOWING")
                fail!("expected PRECEDING or FOLLOWING") unless direction
                amount.nil? ? "UNBOUNDED #{direction}" : "#{amount} #{direction}"
              end

              # An expression of `ORDER BY`, with its order and where its NULLs sort.
              def order_by_expression
                expression = expr
                order = one_of("ASC", "DESC")
                if order.nil? && dialect.postgres? && keyword("USING")
                  operator = advance
                  fail! if operator.nil?
                  order = "USING #{operator.value}"
                end
                nulls = if keywords("NULLS", "FIRST") then " NULLS FIRST"
                        elsif keywords("NULLS", "LAST") then " NULLS LAST"
                        else ""
                        end
                "#{expression}#{order ? " #{order}" : ''}#{nulls}"
              end
            end
          end
        end
      end
    end
  end
end
