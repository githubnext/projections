# frozen_string_literal: true

require "prism"

module GitHubNext
  module Projections
    module Rails
      module Ruby
        # Why source Prism can't parse doesn't parse, as the reader says it: an unterminated string, heredoc, regular
        # expression or interpolation (at the line its file ends on), a block never closed (at the line of the
        # innermost one it found open) or a closing word or bracket that closes nothing; otherwise Prism's own words.
        class Unbalanced
          # The tokens that open a group the reader skips whole, and the token type that closes it.
          GROUPS = {
            KEYWORD_DO: :KEYWORD_END, KEYWORD_DO_LOOP: :KEYWORD_END, KEYWORD_DEF: :KEYWORD_END,
            KEYWORD_CLASS: :KEYWORD_END, KEYWORD_MODULE: :KEYWORD_END, KEYWORD_BEGIN: :KEYWORD_END,
            KEYWORD_CASE: :KEYWORD_END, KEYWORD_FOR: :KEYWORD_END, KEYWORD_IF: :KEYWORD_END,
            KEYWORD_UNLESS: :KEYWORD_END, KEYWORD_WHILE: :KEYWORD_END, KEYWORD_UNTIL: :KEYWORD_END,
            PARENTHESIS_LEFT: :PARENTHESIS_RIGHT, PARENTHESIS_LEFT_PARENTHESES: :PARENTHESIS_RIGHT,
            BRACKET_LEFT: :BRACKET_RIGHT, BRACKET_LEFT_ARRAY: :BRACKET_RIGHT,
            BRACE_LEFT: :BRACE_RIGHT, LAMBDA_BEGIN: :BRACE_RIGHT
          }.freeze

          # The words that end a block's statements, which close nothing at the start of a file's.
          TERMINATORS = %i[KEYWORD_END KEYWORD_ELSE KEYWORD_ELSIF KEYWORD_WHEN KEYWORD_IN KEYWORD_RESCUE KEYWORD_ENSURE
                           PARENTHESIS_RIGHT].freeze

          # What each literal that can be left open is called, and the token that ends it.
          LITERALS = {
            STRING_BEGIN: [:STRING_END, "unterminated string"],
            REGEXP_BEGIN: [:REGEXP_END, "unterminated regular expression"],
            EMBEXPR_BEGIN: [:EMBEXPR_END, "unterminated interpolation"],
            PERCENT_LOWER_W: [:STRING_END, "unterminated string"], PERCENT_UPPER_W: [:STRING_END, "unterminated string"],
            PERCENT_LOWER_I: [:STRING_END, "unterminated string"], PERCENT_UPPER_I: [:STRING_END, "unterminated string"],
            SYMBOL_BEGIN: [:STRING_END, "unterminated string"], BACKTICK: [:STRING_END, "unterminated string"]
          }.freeze

          def initialize(source, path, errors)
            @source = source
            @path = path
            @errors = errors
            @tokens = Prism.lex(source).value.map(&:first).reject { |token| ignored?(token) }
          end

          # The `SyntaxError` the source fails with.
          def error
            literal || group || prism
          end

          private

          def ignored?(token)
            %i[COMMENT EMBDOC_BEGIN EMBDOC_LINE EMBDOC_END NEWLINE IGNORED_NEWLINE __END__ EOF].include?(token.type)
          end

          def failure(line, reason)
            SyntaxError.new(@path, line, reason)
          end

          # The first literal left open, by where it starts.
          def literal
            open = []
            @tokens.each do |token|
              if token.type == :HEREDOC_START
                open << [token, :HEREDOC_END]
              elsif LITERALS.key?(token.type) && !(token.type == :SYMBOL_BEGIN && token.value == ":")
                open << [token, LITERALS.fetch(token.type).first]
              elsif open.any? && open.last.last == token.type
                open.pop
              end
            end
            first = open.min_by { |token, _| token.location.start_offset }
            return nil unless first

            token, = first
            return heredoc(token) if token.type == :HEREDOC_START

            failure(@source.count("\n") + 1, LITERALS.fetch(token.type).last)
          end

          # A heredoc never terminated, at the line after the last its body reads.
          def heredoc(token)
            terminator = token.value[/\A<<[~-]?['"`]?([^'"`]+)/, 1].to_s
            newline = @source.byteslice(token.location.end_offset..).to_s.index("\n")
            line = token.location.start_line
            line += 1 + @source.byteslice(token.location.end_offset..).to_s[(newline + 1)..].to_s.lines.count if newline
            failure(line, "heredoc #{terminator} is not terminated")
          end

          # A group never closed, or a closing token that closes nothing, as the reader finds one skipping groups whole
          # from the start of the file.
          def group
            index = 0
            while index < @tokens.length
              token = @tokens[index]
              return failure(token.location.start_line, "unexpected `#{token.value}`") if TERMINATORS.include?(token.type)

              index = skip(index)
              return index if index.is_a?(SyntaxError)
            end
            nil
          end

          # The index after the token at `index`, or the whole group it opens; a `SyntaxError` when that is never closed.
          def skip(index)
            token = @tokens[index]
            close = GROUPS[token.type]
            return index + 1 unless close

            index += 1
            while index < @tokens.length
              return index + 1 if @tokens[index].type == close

              index = skip(index)
              return index if index.is_a?(SyntaxError)
            end
            failure(token.location.start_line, "this block is never closed")
          end

          # Prism's first error, where it is.
          def prism
            first = @errors.min_by { |error| error.location.start_offset }
            failure(first.location.start_line, first.message)
          end
        end
        private_constant :Unbalanced
      end
    end
  end
end
