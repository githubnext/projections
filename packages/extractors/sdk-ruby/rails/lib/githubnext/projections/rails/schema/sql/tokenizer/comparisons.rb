# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # The tokenizer's operators that start with a comparison or a sigil, and dollar-quoted strings.
          class Tokenizer
            private

            def less
              getch
              case peek
              when "="
                getch
                case peek
                when ">" then consume_operator("<=>", :spaceship)
                when "+", "-" then make(:lt_eq, "<=")
                else operator("<=", :lt_eq)
                end
              when "|" then geometric? ? consume_operator("<<|", :geometric) : operator("<", :lt)
              when ">" then consume_operator("<>", :neq)
              when "<"
                if geometric?
                  getch
                  peek == "|" ? consume_operator("<<|", :geometric) : operator("<<", :shift_left)
                else
                  consume_operator("<<", :shift_left)
                end
              when "+" then make(:lt, "<")
              when "-"
                return operator("<", :lt) unless geometric?
                return make(:lt, "<") unless peek(1) == ">"

                getch
                consume_operator("<->", :geometric)
              when "^" then geometric? ? consume_operator("<^", :geometric) : operator("<", :lt)
              when "@" then consume_operator("<@", :arrow_at)
              else operator("<", :lt)
              end
            end

            def greater
              getch
              case peek
              when "=" then consume_operator(">=", :gt_eq)
              when ">" then consume_operator(">>", :shift_right)
              when "^" then geometric? ? consume_operator(">^", :geometric) : operator(">", :gt)
              else operator(">", :gt)
              end
            end

            def ampersand
              getch
              case peek
              when ">"
                return operator("&", :ampersand) unless geometric?

                # One `getch`, for the `>`: sqlparser takes the character after it too, so its reader fails on
                # `&>'(1,1),(0,0)'::box`, and this one reads it.
                getch
                make(:geometric, "&>")
              when "<"
                return operator("&", :ampersand) unless geometric?

                getch
                peek == "|" ? getch && make(:geometric, "&<|") : operator("&<", :geometric)
              when "&"
                getch
                operator("&&", :overlap)
              else operator("&", :ampersand)
              end
            end

            def tilde
              getch
              case peek
              when "*" then consume_operator("~*", :regex)
              when "=" then geometric? ? consume_operator("~=", :geometric) : operator("~", :tilde)
              when "~"
                return operator("~", :tilde) unless @dialect.postgres?

                getch
                peek == "*" ? consume_operator("~~*", :regex) : operator("~~", :regex)
              else operator("~", :tilde)
              end
            end

            def sharp
              if @dialect.mysql?
                getch
                return make(:comment, scan(/[^\n]*/), extra: :line)
              end
              getch
              case peek
              when "-" then consume_operator("#-", :hash_minus)
              when ">"
                getch
                peek == ">" ? consume_operator("#>>", :hash_long_arrow) : operator("#>", :hash_arrow)
              when " " then make(:sharp, "#")
              when "#" then geometric? ? consume_operator("##", :geometric) : operator("#", :sharp)
              else operator("#", :sharp)
              end
            end

            def at_sign
              getch
              following = peek
              case following
              when "@"
                getch
                return make(:at_at, "@@") if geometric?

                after = peek
                return make(:at_at, "@@") if after.nil? || after == " " || !@dialect.identifier_start?("@")

                getch
                return word("@@#{after}")
              when "-"
                if geometric?
                  getch
                  return peek == "@" ? getch && make(:geometric, "@-@") : operator("@-", nil)
                end
              when ">" then return getch && make(:at_arrow, "@>")
              when "?" then return getch && make(:at_question, "@?")
              when " ", "'", '"', "`" then return make(:at_sign, "@")
              end
              return make(:at_sign, "@") unless following && @dialect.identifier_start?("@")

              getch
              word("@#{following}")
            end

            def question
              getch
              unless geometric?
                return make(:placeholder, "?#{take_while { |char| char.match?(/\p{N}/) }}")
              end

              case peek
              when "|"
                getch
                peek == "|" ? getch && make(:geometric, "?||") : make(:question_pipe, "?|")
              when "&" then getch && make(:question_and, "?&")
              when "-"
                getch
                peek == "|" ? getch && make(:geometric, "?-|") : make(:geometric, "?-")
              when "#" then getch && make(:geometric, "?#")
              else make(:question, "?")
              end
            end

            def dollar
              getch
              return dollar_body(nil) if peek == "$" && !@dialect.sqlite?

              name = @dialect.sqlite? ? scan(/[\p{Alnum}_$]*/) : scan(/[\p{Alnum}_]*/)
              return make(:placeholder, "$#{name}") unless peek == "$" && !@dialect.sqlite?

              getch
              delimiter = "$#{name}$"
              @scanner.pos = @pos
              skipped = @scanner.skip_until(Regexp.new(Regexp.escape(delimiter)))
              if skipped.nil?
                advance(@text.bytesize - @pos)
                error("Unterminated dollar-quoted, expected $")
              end
              body = advance(skipped).delete_suffix(delimiter)
              make(:dollar, body, extra: name.empty? ? nil : name)
            end

            # `$$...$$`.
            def dollar_body(_tag)
              getch
              value = +""
              previous = nil
              terminated = false
              while (char = peek)
                if previous == "$"
                  if char == "$"
                    getch
                    terminated = true
                    break
                  end
                  value << "$" << char
                elsif char != "$"
                  value << char
                end
                previous = char
                getch
              end
              error("Unterminated dollar-quoted string") if !terminated && peek.nil?
              make(:dollar, value)
            end
          end
        end
      end
    end
  end
end
