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
            end
          end
        end
      end
    end
  end
end

require_relative "expressions/prefixes"
require_relative "expressions/forms"
require_relative "expressions/infixes"
require_relative "expressions/functions"
