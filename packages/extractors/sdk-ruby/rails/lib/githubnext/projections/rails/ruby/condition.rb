# frozen_string_literal: true

require "prism"

module GitHubNext
  module Projections
    module Rails
      module Ruby
        # A conditional's condition as the Rust reader read it from its tokens.
        module Condition
          module_function

          # The tokens a condition reads past as one group, as the Rust reader did: a bracket, an interpolation, or a
          # keyword that opens a block (`do`, `begin`, `case`, `if` that isn't a modifier), each to its own end.
          GROUP_OPENING = %i[
            PARENTHESIS_LEFT PARENTHESIS_LEFT_PARENTHESES BRACKET_LEFT BRACKET_LEFT_ARRAY BRACE_LEFT LAMBDA_BEGIN
            EMBEXPR_BEGIN KEYWORD_DO KEYWORD_DO_LOOP KEYWORD_DEF KEYWORD_CLASS KEYWORD_MODULE KEYWORD_BEGIN
            KEYWORD_CASE KEYWORD_FOR KEYWORD_IF KEYWORD_UNLESS KEYWORD_WHILE KEYWORD_UNTIL
          ].freeze
          GROUP_CLOSING = %i[PARENTHESIS_RIGHT BRACKET_RIGHT BRACE_RIGHT EMBEXPR_END KEYWORD_END].freeze
          # The tokens that end a condition's line outside a group: a line break Ruby reads on past (after `&&`) too.
          LINE_ENDS = %i[NEWLINE IGNORED_NEWLINE].freeze

          # A condition's text as written on its line, as the Rust reader read it from its tokens: through the last
          # token before the line ends outside a group (`GROUP_OPENING`), so what brackets or a block hold, a string's
          # text (a `)` inside quotes too) and a line a backslash continues stay in it, and a comment ending the line
          # doesn't.
          def text(source)
            depth = 0
            ending = 0
            Prism.lex(source).value.each do |token, _state|
              type = token.type
              break if type == :EOF || (depth.zero? && line_end?(token))
              next if type == :COMMENT || LINE_ENDS.include?(type)

              depth += 1 if GROUP_OPENING.include?(type)
              depth -= 1 if GROUP_CLOSING.include?(type) && depth.positive?
              ending = token.location.end_offset
            end
            source.byteslice(0, ending)
          end

          # Whether `token` ends a condition's line: a line break, or a comment running to one.
          def line_end?(token)
            LINE_ENDS.include?(token.type) || (token.type == :COMMENT && token.value.end_with?("\n"))
          end
        end
      end
    end
  end
end
