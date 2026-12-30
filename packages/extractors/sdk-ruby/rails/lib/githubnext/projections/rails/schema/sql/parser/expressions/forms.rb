# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # The expressions with a syntax of their own: CASE, CAST, EXTRACT, TRIM, INTERVAL, subscripts and compound names.
            module Expressions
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
            end
          end
        end
      end
    end
  end
end
