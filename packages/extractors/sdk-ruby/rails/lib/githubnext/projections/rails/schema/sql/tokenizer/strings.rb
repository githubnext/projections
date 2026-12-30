# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # The tokenizer's strings: quoted, prefixed and escaped literals, as sqlparser reads them.
          class Tokenizer
            private

            def prefixed_byte_string(char)
              return identifier_or_other(char) if @dialect.sqlite?

              getch
              case peek
              when "'" then make(:byte_string, quoted_string("'", false))
              when '"' then make(:byte_string_double, quoted_string('"', false))
              else word(char)
              end
            end

            def prefixed_national_string(char)
              getch
              return word(char) unless peek == "'" && !@dialect.sqlite?

              make(:national, quoted_string("'", @dialect.mysql?))
            end

            def prefixed_escaped_string(char)
              return identifier_or_other(char) unless @dialect.postgres?

              line = @line
              getch
              return word(char) unless peek == "'"

              make(:escaped, escaped_string(line))
            end

            def prefixed_unicode_string(char)
              return identifier_or_other(char) unless @dialect.postgres?

              getch
              if peek == "&" && peek(1) == "'"
                getch
                return make(:unicode, unicode_string)
              end
              word(char)
            end

            def prefixed_hex_string(char)
              getch
              return word(char) unless peek == "'"

              make(:hex, quoted_string("'", true))
            end

            def double_quote
              return delimited_or_other('"') if @dialect.delimited_identifier_start?('"')

              make(:double_string, quoted_string('"', @dialect.mysql?))
            end

            def delimited_or_other(char)
              return punctuation(char) unless @dialect.delimited_identifier_start?(char)

              line = @line
              getch
              close = char == "[" ? "]" : char
              value = +""
              loop do
                current = getch
                error("Expected close delimiter '#{close}' before EOF.", line) if current.nil?
                if current == close
                  break unless peek == close

                  getch
                end
                value << current
              end
              make(:word, value, quote: char)
            end

            def identifier_or_other(char)
              return punctuation(char) unless @dialect.identifier_start?(char)

              getch
              word(char)
            end

            # A string literal quoted by `quote`, whose quote is doubled inside it, and, with `backslash`, escaped by
            # a backslash (mysqldump's).
            def quoted_string(quote, backslash)
              line = @line
              getch
              value = +""
              ordinary = backslash ? /[^#{Regexp.escape(quote)}\\]+/ : /[^#{Regexp.escape(quote)}]+/
              loop do
                value << scan(ordinary)
                char = peek
                error("Unterminated string literal", line) if char.nil?
                if char == quote
                  getch
                  return value unless peek == quote

                  value << getch
                else
                  getch
                  following = peek
                  next unless following

                  value << backslash_escape(following)
                  getch
                end
              end
            end

            BACKSLASH = {"0" => "\0", "a" => "\a", "b" => "\b", "f" => "\f", "n" => "\n", "r" => "\r", "t" => "\t",
                         "Z" => "\x1A"}.freeze

            def backslash_escape(char)
              return "\\#{char}" if @dialect.mysql? && ["%", "_"].include?(char)

              BACKSLASH.fetch(char, char)
            end

            # PostgreSQL's `E'...'`, its backslash escapes read.
            def escaped_string(line)
              getch
              value = +""
              loop do
                char = getch
                error("Unterminated encoded string literal", line) if char.nil?
                if char == "'"
                  return value unless peek == "'"

                  value << getch
                  next
                end
                unless char == "\\"
                  value << char
                  next
                end
                escaped = escape(getch)
                error("Unterminated encoded string literal", line) if escaped.nil? || escaped == "\0"
                value << escaped
              end
            end

            def escape(char)
              case char
              when nil then nil
              when "b" then "\b"
              when "f" then "\f"
              when "n" then "\n"
              when "r" then "\r"
              when "t" then "\t"
              when "u" then unicode_escape(4)
              when "U" then unicode_escape(8)
              when "x"
                digits = take_up_to(2) { |c| c.match?(/[0-9A-Fa-f]/) }
                digits.empty? ? "x" : byte(digits.to_i(16))
              when "0".."7" then byte((char + take_up_to(2) { |c| c.match?(/[0-7]/) }).to_i(8))
              else char
              end
            end

            def take_up_to(count)
              taken = +""
              while taken.length < count && (char = peek) && yield(char)
                taken << getch
              end
              taken
            end

            def byte(number)
              number &= 0xFF
              number <= 127 ? number.chr : nil
            end

            def unicode_escape(count)
              digits = +""
              count.times do
                char = getch
                return nil if char.nil?

                digits << char
              end
              return nil unless digits.match?(/\A[0-9A-Fa-f]+\z/)

              code = digits.to_i(16)
              code > 0x10FFFF || code.between?(0xD800, 0xDFFF) ? nil : code.chr(Encoding::UTF_8)
            end

            # PostgreSQL's `U&'...'`.
            def unicode_string
              getch
              value = +""
              loop do
                char = getch
                error("Unterminated unicode encoded string literal") if char.nil?
                case char
                when "'"
                  return value unless peek == "'"

                  value << getch
                when "\\"
                  if peek == "\\"
                    value << getch
                  elsif peek == "+"
                    getch
                    value << hex_character(6)
                  else
                    value << hex_character(4)
                  end
                else value << char
                end
              end
            end

            def hex_character(count)
              digits = +""
              count.times do
                char = getch
                error("Unexpected EOF while parsing hex digit in escaped unicode string.") if char.nil?
                error("Invalid hex digit in escaped unicode string: #{char}") unless char.match?(/[0-9A-Fa-f]/)
                digits << char
              end
              code = digits.to_i(16)
              error("Invalid unicode character: #{digits}") if code > 0x10FFFF || code.between?(0xD800, 0xDFFF)
              code.chr(Encoding::UTF_8)
            end

            def underscores? = @dialect.postgres? || @dialect.sqlite?
          end
        end
      end
    end
  end
end
