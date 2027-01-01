# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # The port of sqlparser's parser, for the statements a dump writes that reading it applies: `CREATE TABLE`,
          # `ALTER TABLE`'s constraints and defaults, `CREATE INDEX`, `CREATE VIEW`, `CREATE TYPE ... AS ENUM`,
          # `CREATE EXTENSION`, `COMMENT ON` and `INSERT`. It accepts what sqlparser accepts of them, in the same
          # dialect, and fails where sqlparser fails, as far as dumps write them; a statement it fails on is a
          # statement not read, as one sqlparser fails on is.
          class Parser
            # The parser can't read the statement.
            class Error < StandardError; end

            # The tree of a statement's `tokens`, when the parser reads every one of them, but a materialized view's
            # `WITH [NO] DATA`, which pg_dump writes after its query; nil otherwise, or for a statement reading a dump
            # doesn't apply.
            def self.statement(tokens, dialect)
              parser = new(tokens, dialect)
              ast = parser.statement
              rest = parser.rest
              materialized = ast.is_a?(Ast::CreateView) && ast.materialized
              complete = rest.empty? || (materialized && [%w[WITH NO DATA], %w[WITH DATA]].include?(rest))
              complete ? ast : nil
            rescue Error
              nil
            end

            attr_reader :dialect

            def initialize(tokens, dialect)
              @tokens = tokens
              @dialect = dialect
              @index = 0
              @column_definition = false
            end

            # The tokens not read, each word upper-cased.
            def rest
              @tokens[@index..].map { |token| token.word? ? token.value.upcase(:ascii) : token.value.to_s }
            end

            def statement
              first = advance
              fail! unless first&.word?
              case first.keyword
              when "CREATE" then create
              when "ALTER" then alter
              when "COMMENT"
                fail! unless dialect.postgres?
                comment
              when "INSERT" then insert
              when "REPLACE"
                fail! if dialect.postgres?
                insert
              else fail!
              end
            end

            include Expressions
            include Types
            include Queries
            include Definitions

            private

            def fail!(message = "unexpected token")
              raise Error, message
            end

            def peek(ahead = 0) = @tokens[@index + ahead]

            def advance
              token = @tokens[@index]
              @index += 1
              token
            end

            def previous = @tokens[@index - 1]

            def peek_is?(type, ahead = 0) = peek(ahead)&.type == type

            def consume(type)
              return false unless peek_is?(type)

              @index += 1
              true
            end

            def expect(type)
              fail!("expected #{type}") unless consume(type)
            end

            def peek_keyword?(keyword, ahead = 0) = peek(ahead)&.keyword == keyword

            def keyword(word)
              return false unless peek_keyword?(word)

              @index += 1
              true
            end

            def keywords(*words)
              return false unless words.each_with_index.all? { |word, at| peek_keyword?(word, at) }

              @index += words.length
              true
            end

            def peek_keywords?(*words) = words.each_with_index.all? { |word, at| peek_keyword?(word, at) }

            def one_of(*words)
              word = peek&.keyword
              return nil unless words.include?(word)

              @index += 1
              word
            end

            def expect_keyword(word)
              fail!("expected #{word}") unless keyword(word)
            end

            def expect_keywords(*words)
              fail!("expected #{words.join(' ')}") unless keywords(*words)
            end

            # The result of the block, or nil when it fails, with nothing read.
            def maybe
              start = @index
              yield
            rescue Error
              @index = start
              nil
            end

            def with_column_definition(state)
              before = @column_definition
              @column_definition = state
              yield
            ensure
              @column_definition = before
            end

            # Items the block reads, separated by commas.
            def comma_separated
              items = [yield]
              items << yield while consume(:comma)
              items
            end

            # Items the block reads, separated by commas, or none when `close` follows.
            def comma_separated0(close)
              return [] if peek_is?(close)

              comma_separated { yield }
            end

            def ident(token)
              Ast::Ident.new(value: token.value, quote: token.quote, line: token.line)
            end

            # An identifier: a word, or a string (`'name'`, MySQL's `"name"`).
            def identifier
              token = advance
              case token&.type
              when :word then ident(token)
              when :string then Ast::Ident.new(value: token.value, quote: "'", line: token.line)
              when :double_string then Ast::Ident.new(value: token.value, quote: '"', line: token.line)
              else fail!("expected an identifier")
              end
            end

            def optional_identifier = maybe { identifier }

            def object_name
              parts = [identifier]
              parts << identifier while consume(:period)
              Ast::ObjectName.new(parts:)
            end

            def parenthesized_identifiers(optional: false, allow_empty: false)
              unless consume(:lparen)
                return [] if optional

                fail!("expected a list of columns in parentheses")
              end
              if allow_empty && consume(:rparen)
                return []
              end

              columns = comma_separated { identifier }
              expect(:rparen)
              columns
            end

            def literal_uint
              token = advance
              fail!("expected literal int") unless token&.type == :number && token.value.match?(/\A[0-9]+\z/)
              number = token.value.to_i
              fail!("number too large") if number >= 2**64
              number
            end

            def signed_integer
              negative = consume(:minus)
              consume(:plus) unless negative
              token = peek
              fail!("expected number") unless token&.type == :number && token.value.match?(/\A[0-9]+\z/)
              advance
              value = token.value.to_i
              fail!("number too large") if value >= 2**63
              negative ? -value : value
            end

            # A string: a single-quoted, MySQL double-quoted, PostgreSQL escaped or Unicode literal.
            def literal_string
              token = advance
              case token&.type
              when :string, :double_string, :unicode then token.value
              when :escaped then dialect.postgres? ? token.value : fail!
              else fail!("expected literal string")
              end
            end

            # The text of a comment: a single-quoted or dollar-quoted string.
            def comment_value
              token = advance
              fail!("expected string literal") unless %i[string dollar].include?(token&.type)
              token.value
            end
          end
        end
      end
    end
  end
end
