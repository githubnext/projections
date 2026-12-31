# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # The tokenizer's numbers and comments.
          class Tokenizer
            private

            # Digits `digit` accepts, with the underscores between them PostgreSQL and SQLite allow.
            def number_part(digit)
              part = +""
              while (char = peek)
                if char.match?(digit)
                  part << getch
                elsif underscores? && char == "_"
                  following = peek(1)
                  error("Unexpected character '_'") if part.empty? || following.nil? || !following.match?(digit)
                  part << getch
                else
                  break
                end
              end
              part
            end

            def number
              char = peek
              if char == "." && peek(1) == "_"
                error("Unexpected character '_'") unless previous_code&.type == :word

                getch
                return make(:period, ".")
              end
              text = number_part(/[0-9]/)
              if text == "0" && @dialect.postgres?
                radix = {"x" => [/[0-9A-Fa-f]/, "a hexadecimal"], "X" => [/[0-9A-Fa-f]/, "a hexadecimal"],
                         "o" => [/[0-7]/, "an octal"], "O" => [/[0-7]/, "an octal"],
                         "b" => [/[01]/, "a binary"], "B" => [/[01]/, "a binary"]}[peek]
                return non_decimal(*radix) if radix
              end
              if text == "0" && peek == "x"
                getch
                return make(:hex, number_part(/[0-9A-Fa-f]/))
              end
              text << getch if peek == "."
              return make(:period, ".") if text == "." && @dialect.mysql? && previous&.type == :word

              text << number_part(/[0-9]/)
              return make(:period, ".") if text == "."

              exponent = exponent_part
              text << exponent
              if @dialect.mysql?
                if exponent.empty?
                  rest = scan(@word)
                  return make(:word, text + rest) unless rest.empty?
                elsif previous&.type == :period
                  return make(:word, text)
                end
              end
              long = peek == "L"
              getch if long
              make(:number, text, extra: long)
            end

            def exponent_part
              return "" unless ["e", "E"].include?(peek)

              ahead = 1
              ahead += 1 if ["+", "-"].include?(peek(1))
              following = peek(ahead)
              return "" unless following&.match?(/[0-9]/) || (following == "_" && underscores?)

              exponent = +""
              ahead.times { exponent << getch }
              exponent << number_part(/[0-9]/)
            end

            def non_decimal(digit, name)
              text = +"0"
              text << getch
              text << getch if peek == "_"
              digits = number_part(digit)
              error("Expected #{name} digit after '#{text[0, 2]}'") if digits.empty?
              make(:number, text + digits, extra: false)
            end

            def comment_line
              scan(@dialect.postgres? ? /[^\n\r]*/ : /[^\n]*/)
            end

            def multiline_comment
              value = +""
              depth = 1
              loop do
                char = getch
                if char.nil?
                  return make(:comment, value, extra: :multi) if @dialect.sqlite?

                  error("Unexpected EOF while in a multi-line comment")
                end
                if char == "/" && peek == "*" && @dialect.postgres?
                  value << "/" << getch
                  depth += 1
                elsif char == "*" && peek == "/"
                  getch
                  depth -= 1
                  return make(:comment, value, extra: :multi) if depth.zero?

                  value << "*/"
                else
                  value << char
                end
              end
            end

            # An operator `prefix` starts: PostgreSQL's own operator when more operator characters follow, else
            # `type`; with no `type`, an error.
            def operator(prefix, type)
              custom = +""
              custom << getch while (char = peek) && @dialect.custom_operator_part?(char)
              return make(:operator, prefix + custom) unless custom.empty?
              return make(type, prefix) if type

              error("Expected a valid binary operator after '#{prefix}'")
            end

            def consume_operator(prefix, type)
              getch
              operator(prefix, type)
            end

            def geometric? = @dialect.postgres?
          end
        end
      end
    end
  end
end
