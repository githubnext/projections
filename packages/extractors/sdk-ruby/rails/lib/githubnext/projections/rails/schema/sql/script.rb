# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # The text of a file, to give back the text between two tokens by where they are: a line and a character
          # column, as sqlparser places them.
          class Source
            def initialize(text)
              @text = text
              @lines = [0]
              text.each_byte.with_index { |byte, at| @lines << at + 1 if byte == 10 }
            end

            # The byte offset of a 1-based line and character column; the end of the text past it.
            def offset(line, column)
              start = line.positive? ? @lines[line - 1] : nil
              return @text.bytesize if start.nil?

              count = [column - 1, 0].max
              window = @text.byteslice(start, (count * 4) + 4) || ""
              start + window.each_char.first(count).sum(&:bytesize)
            end

            def between(from, to)
              from = offset(*from)
              to = offset(*to)
              @text.byteslice(from, [to, from].max - from)
            end

            # The rest of the line from a place, trimmed.
            def line_from(line, column)
              rest = @text.byteslice(offset(line, column)..) || ""
              first = rest[/\A[^\n]*/].delete_suffix("\r")
              first.gsub(/\A\p{White_Space}+|\p{White_Space}+\z/, "")
            end
          end

          # A statement's tokens, without whitespace and comments, and the source text between them.
          class Tokens
            attr_reader :tokens

            def initialize(source, tokens)
              @source = source
              @tokens = tokens
            end

            def length = @tokens.length

            # The line the statement starts on.
            def line = @tokens.first&.line || 0

            # The statement's first line, as listed when it isn't read.
            def first_line
              first = @tokens.first
              first ? @source.line_from(first.line, first.column) : ""
            end

            # The leading words, upper-cased: `CREATE`, `FUNCTION`, ...
            def words
              @tokens.take_while(&:word?).map { |token| token.value.upcase(:ascii) }
            end

            # The source text of tokens `from..to`.
            def text(from, to)
              first = @tokens[from]
              last = @tokens[to]
              return "" unless first && last && from <= to && from >= 0 && to >= 0

              @source.between([first.line, first.column], [last.end_line, last.end_column])
            end

            def keyword?(at, word) = at >= 0 && @tokens[at]&.keyword == word

            def is?(at, type) = at >= 0 && @tokens[at]&.type == type

            # The `)` that closes the `(` at `open`.
            def closing(open)
              depth = 0
              (open...@tokens.length).each do |at|
                case @tokens[at].type
                when :lparen then depth += 1
                when :rparen
                  return nil if depth.zero?

                  depth -= 1
                  return at if depth.zero?
                end
              end
              nil
            end

            # The indexes in `from...to` outside any parentheses opened in that range; a `(` at the top level is itself
            # included.
            def top_level(from, to)
              depth = 0
              found = []
              (from...[to, @tokens.length].min).each do |at|
                case @tokens[at].type
                when :lparen
                  found << at if depth.zero?
                  depth += 1
                when :rparen then depth = [depth - 1, 0].max
                else found << at if depth.zero?
                end
              end
              found
            end

            # The first top-level token in `from...to` the block accepts.
            def find(from, to)
              top_level(from, to).find { |at| yield(@tokens[at]) }
            end

            def find_keyword(from, to, word) = find(from, to) { |token| token.keyword == word }

            # The first top-level `(` in `from...to`.
            def open(from, to) = find(from, to) { |token| token.type == :lparen }

            # The ranges `[start, end)` between top-level commas in `from...to`.
            def items(from, to)
              found = []
              start = from
              top_level(from, to).each do |at|
                next unless is?(at, :comma)

                found << [start, at]
                start = at + 1
              end
              found << [start, to] if start < to
              found
            end

            # The text inside the parentheses that open at `open`; with `unwrap`, without a further pair around all of
            # it (a `CHECK ((a > 0))`'s own).
            def inside(open, unwrap)
              close = closing(open)
              return nil if close.nil? || close.zero?

              from = open + 1
              to = close - 1
              if unwrap && is?(from, :lparen) && closing(from) == to
                from += 1
                to -= 1
              end
              text(from, to)
            end
          end

          # One statement: its tokens and what the parser reads it as (nil when it doesn't read all of it).
          class Statement
            # The words a statement's kind leaves out: `CREATE OR REPLACE VIEW` is a `CREATE VIEW`.
            MODIFIERS = %w[OR REPLACE UNIQUE MATERIALIZED TEMPORARY TEMP UNLOGGED ONLY IF NOT EXISTS ON].freeze

            attr_reader :tokens

            def initialize(tokens, dialect)
              @tokens = tokens
              @dialect = dialect
            end

            def ast
              return @ast if defined?(@ast)

              @ast = Parser.statement(@tokens.tokens, @dialect)
            end

            def line = @tokens.line

            def words = @tokens.words

            # Its kind, as a note names it: `CREATE FUNCTION`, `ALTER TABLE`, from its first word on.
            def kind
              words = @tokens.tokens.drop_while { |token| !token.word? }.take_while(&:word?)
                             .map { |token| token.value.upcase(:ascii) }
              kept = words.reject { |word| MODIFIERS.include?(word) }
              verb, object = kept
              if verb && object && %w[CREATE ALTER DROP COMMENT GRANT].include?(verb) then "#{verb} #{object}"
              elsif verb then verb
              else "statement"
              end
            end
          end

          # A dump's statements, split at their semicolons, as its tool wrote them.
          module Script
            # The byte order mark a file may start with, or files concatenated into one leave before a statement.
            BYTE_ORDER_MARK = "\uFEFF"

            module_function

            # The statements of the dump `source`, from the file `path`, tokenized in `dialect`; text the tokenizer
            # can't read fails with its line.
            def parse_dump(source, path, dialect)
              tokens = begin
                Tokenizer.tokenize(dialect, source)
              rescue TokenizeError => error
                raise SyntaxError.new(path, error.line, error.message)
              end
              text = Source.new(source)
              chunks = [[]]
              unmarked(tokens).each do |token|
                case token.type
                when :semicolon then chunks << []
                when :whitespace, :comment then next
                else chunks.last << token
                end
              end
              chunks.reject(&:empty?).map { |chunk| Statement.new(Tokens.new(text, chunk), dialect) }
            end

            # `tokens` without a byte order mark that starts a line: the tokenizer reads it as a character of its own,
            # or as the start of the word after it.
            def unmarked(tokens)
              tokens.filter_map do |token|
                next token unless token.column == 1

                if token.type == :char && token.value == BYTE_ORDER_MARK
                  nil
                elsif token.word? && token.quote.nil? && token.value.start_with?(BYTE_ORDER_MARK)
                  token.dup.tap do |word|
                    word.value = token.value.delete_prefix(BYTE_ORDER_MARK)
                    word.column += 1
                  end
                else
                  token
                end
              end
            end
          end
        end
      end
    end
  end
end
