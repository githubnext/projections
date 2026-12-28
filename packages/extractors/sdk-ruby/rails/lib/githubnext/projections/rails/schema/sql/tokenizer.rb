# frozen_string_literal: true

require "strscan"

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # A token: its type (`:word`, `:number`, `:string`, ... or a punctuation's own, such as `:lparen`), its value
          # (a word's or literal's text, unquoted and unescaped), a word's quote (nil when unquoted), a literal's
          # `extra` (a number's `L` suffix, a dollar-quoted string's tag) and where it starts and ends, by line and
          # character column.
          Token = Struct.new(:type, :value, :quote, :extra, :line, :column, :end_line, :end_column) do
            # A word's keyword: its upper-cased value when unquoted, nil otherwise.
            def keyword
              type == :word && quote.nil? ? value.upcase(:ascii) : nil
            end

            def keyword?(*names) = names.include?(keyword)
            def word? = type == :word
            def is?(kind) = type == kind
          end

          # Text the tokenizer can't read (an unclosed string or comment), and the line it is on.
          class TokenizeError < StandardError
            attr_reader :line

            def initialize(message, line)
              @line = line
              super(message)
            end
          end

          # SQL text as a dialect's tokens: the port of sqlparser's tokenizer, as far as dumps write SQL. Each token has
          # the line and character column it starts and ends at; whitespace and comments are kept as `:whitespace`
          # tokens, but for MySQL's `/*!...*/` comments, whose text is read as tokens of its own, placed at the
          # comment's start.
          class Tokenizer
            # Single-character tokens that need no lookahead.
            SIMPLE = {
              "(" => :lparen, ")" => :rparen, "," => :comma, "+" => :plus, "*" => :mul, ";" => :semicolon,
              "\\" => :backslash, "[" => :lbracket, "]" => :rbracket, "{" => :lbrace, "}" => :rbrace
            }.freeze

            def self.tokenize(dialect, text)
              new(dialect, text).tokenize
            end

            def initialize(dialect, text, line: 1, column: 1, tokens: nil, hints: true)
              @dialect = dialect
              @text = text
              @scanner = StringScanner.new(text)
              @pos = 0
              @line = line
              @column = column
              @tokens = tokens || []
              @hints = hints
              @word = Regexp.new("[#{word_class}]*")
            end

            def tokenize
              loop do
                start = [@line, @column]
                token = next_token
                break unless token

                token.line, token.column = start
                token.end_line = @line
                token.end_column = @column
                if @hints && token.type == :comment && token.extra == :multi && @dialect.mysql? &&
                   token.value.start_with?("!")
                  hint(token)
                else
                  @tokens << token
                end
              end
              @tokens
            end

            private

            # The characters a word may continue with, as a regular expression's character class.
            def word_class
              if @dialect.postgres? then "\\p{Alpha}0-9$_[^\\x00-\\x7F]"
              elsif @dialect.mysql? then "\\p{Alpha}_$@0-9[^\\x00-\\x7F]"
              else "A-Za-z_0-9$[^\\x00-\\x7F]"
              end
            end

            # MySQL's `/*!40101 SET ... */`: the statement inside, as tokens placed from the comment's start.
            def hint(comment)
              content = comment.value.delete_prefix("!").sub(/\A[0-9]*/, "")
              return if content.empty?

              Tokenizer.new(@dialect, content, line: comment.line, column: comment.column, tokens: @tokens, hints: false)
                       .tokenize
            end

            def peek(ahead = 0)
              at = @pos
              ahead.times do
                char = @text.byteslice(at, 4)&.[](0)
                return nil if char.nil? || char.empty?

                at += char.bytesize
              end
              char = @text.byteslice(at, 4)&.[](0)
              char.nil? || char.empty? ? nil : char
            end

            def advance(bytes)
              segment = @text.byteslice(@pos, bytes)
              newlines = segment.count("\n")
              if newlines.zero?
                @column += segment.length
              else
                @line += newlines
                @column = 1 + segment[(segment.rindex("\n") + 1)..].length
              end
              @pos += bytes
              segment
            end

            def getch
              char = peek
              advance(char.bytesize) if char
              char
            end

            def scan(pattern)
              @scanner.pos = @pos
              length = @scanner.match?(pattern)
              length ? advance(length) : ""
            end

            def take_while
              taken = +""
              while (char = peek) && yield(char)
                taken << getch
              end
              taken
            end

            def error(message, line = @line)
              raise TokenizeError.new(message, line)
            end

            def make(type, value = nil, quote: nil, extra: nil)
              Token.new(type, value, quote, extra)
            end

            def previous
              @tokens.last
            end

            def previous_code
              @tokens.reverse_each.find { |token| token.type != :whitespace && token.type != :comment }
            end

            def word(first)
              make(:word, first + scan(@word))
            end

            def whitespace?(char) = char.match?(/\p{White_Space}/)

            def next_token
              char = peek
              return nil if char.nil?

              if previous&.type == :period && char.match?(/[A-Za-z]/) && @dialect.mysql?
                getch
                return word(char)
              end
              simple = SIMPLE[char] unless char == "[" && @dialect.sqlite?
              return getch && make(simple, char) if simple

              case char
              when " ", "\t", "\n" then getch && make(:whitespace)
              when "\r"
                getch
                getch if peek == "\n"
                make(:whitespace)
              when "B", "b" then prefixed_byte_string(char)
              when "N", "n" then prefixed_national_string(char)
              when "E", "e" then prefixed_escaped_string(char)
              when "U", "u" then prefixed_unicode_string(char)
              when "X", "x" then prefixed_hex_string(char)
              when "'" then make(:string, quoted_string("'", @dialect.mysql?))
              when '"' then double_quote
              when "`", "[" then delimited_or_other(char)
              when "0".."9", "." then number
              else punctuation(char)
              end
            end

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

                getch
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
