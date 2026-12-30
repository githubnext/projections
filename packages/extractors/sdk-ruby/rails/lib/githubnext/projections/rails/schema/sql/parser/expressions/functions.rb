# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # Function calls: their arguments, clauses, wildcards and windows, and ORDER BY expressions.
            module Expressions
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
