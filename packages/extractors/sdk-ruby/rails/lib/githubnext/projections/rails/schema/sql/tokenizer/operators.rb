# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # The tokenizer's punctuation and the operators that start with it.
          class Tokenizer
            private

            def punctuation(char)
              case char
              when "-" then minus
              when "/"
                getch
                return make(:div, "/") unless peek == "*"

                getch
                multiline_comment
              when "%"
                getch
                return make(:mod, "%") if peek && whitespace?(peek)

                operator("%", :mod)
              when "|" then pipe
              when "=" then equals
              when "!" then exclamation
              when "<" then less
              when ">" then greater
              when ":"
                getch
                case peek
                when ":" then getch && make(:double_colon, "::")
                when "=" then getch && make(:assignment, ":=")
                else make(:colon, ":")
                end
              when "&" then ampersand
              when "^"
                getch
                peek == "@" ? getch && make(:caret_at, "^@") : make(:caret, "^")
              when "~" then tilde
              when "#" then sharp
              when "@" then at_sign
              when "?" then question
              when "$" then @dialect.identifier_start?("$") ? identifier("$") : dollar
              else
                return identifier(char) if @dialect.identifier_start?(char)

                getch
                make(whitespace?(char) ? :whitespace : :char, char)
              end
            end

            def identifier(char)
              getch
              word(char)
            end

            def minus
              getch
              case peek
              when "-"
                following = peek(1)
                if !@dialect.mysql? || (following && whitespace?(following))
                  getch
                  return make(:comment, comment_line, extra: :line)
                end
                operator("-", :minus)
              when ">"
                getch
                peek == ">" ? consume_operator("->>", :long_arrow) : operator("->", :arrow)
              else operator("-", :minus)
              end
            end

            def pipe
              getch
              case peek
              when "/" then consume_operator("|/", :square_root)
              when "|"
                getch
                peek == "/" ? consume_operator("||/", :cube_root) : operator("||", :concat)
              when "&"
                return operator("|", :pipe) unless geometric?

                getch
                peek == ">" ? consume_operator("|&>", :geometric) : operator("|&", nil)
              when ">"
                return operator("|", :pipe) unless geometric?

                getch
                peek == ">" ? consume_operator("|>>", :geometric) : operator("|>", nil)
              else operator("|", :pipe)
              end
            end

            def equals
              getch
              case peek
              when ">" then getch && make(:rarrow, "=>")
              when "=" then getch && make(:double_eq, "==")
              else make(:eq, "=")
              end
            end

            def exclamation
              getch
              case peek
              when "=" then getch && make(:neq, "!=")
              when "!" then getch && make(:double_exclamation, "!!")
              when "~"
                getch
                case peek
                when "*" then getch && make(:regex, "!~*")
                when "~"
                  return make(:regex, "!~") unless @dialect.postgres?

                  getch
                  peek == "*" ? getch && make(:regex, "!~~*") : make(:regex, "!~~")
                else make(:regex, "!~")
                end
              else make(:exclamation, "!")
              end
            end
          end
        end
      end
    end
  end
end
