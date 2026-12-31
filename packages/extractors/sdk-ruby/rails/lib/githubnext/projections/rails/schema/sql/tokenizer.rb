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
          end
        end
      end
    end
  end
end

require_relative "tokenizer/strings"
require_relative "tokenizer/numbers"
require_relative "tokenizer/operators"
require_relative "tokenizer/comparisons"
