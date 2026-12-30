# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # Infix operators and the predicates that follow an expression: IS, LIKE, IN and BETWEEN.
            module Expressions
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
            end
          end
        end
      end
    end
  end
end
