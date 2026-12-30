# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # An expression's start: literals, names, typed strings and what a keyword begins.
            module Expressions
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
            end
          end
        end
      end
    end
  end
end
