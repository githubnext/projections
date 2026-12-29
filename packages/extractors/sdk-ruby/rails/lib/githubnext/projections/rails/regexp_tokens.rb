# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      # The tokens of a Ruby regular expression's source, as inflection rules write them: escapes with their argument,
      # group headers, counts, classes (with the classes they nest) and single characters.
      module RegexpTokens
        module_function

        # How long the escapes that take an argument are, before it: `\x41`, `\u00df`, `\p{L}`, `\k<name>`, `\cA`.
        ESCAPE_DIGITS = {"x" => 2, "u" => 4}.freeze
        # The closing character of an escape's or a group name's argument, by its opening one.
        ESCAPE_CLOSING = {"{" => "}", "<" => ">", "'" => "'"}.freeze

        # A `\x` or `\u` escape, as the Rust reader's regular expressions read one: `\xdf`, `\x{df}`, `\u00df` or
        # `\u{df}`, each a code point.
        CODE_POINT = /\\(?:x(?:\{(\h+)\}|(\h{1,2}))|u(?:\{(\h+)\}|(\h{4})))/
        # An escaped backslash, which escapes nothing after it, or a `\x` or `\u` escape.
        ESCAPED = /\\\\|#{CODE_POINT}/o
        # The letters and marks, which fold.
        LETTER = /[\p{L}\p{M}]/

        # `text` (a token or a class) with its `\x` and `\u` escapes read as the Rust reader read them, each the code
        # point it names (`\xdf` is `ß`, where Ruby reads a byte): a letter as itself, so it folds as one written so,
        # anything else as `\u{…}`. Every other escape stays as written.
        def code_points(text)
          text.gsub(ESCAPED) do |escape|
            next escape if escape == "\\\\"

            character = Regexp.last_match.captures.compact.first.to_i(16).chr(Encoding::UTF_8)
            character.match?(LETTER) ? character : format("\\u{%X}", character.ord)
          end
        rescue RangeError
          text
        end

        # How long the token at `index` of `source` is: an escape, a group header, a count, a class or one character.
        def length(source, index)
          character = source[index]
          if character == "\\" then escape_length(source, index)
          elsif character == "(" && source[index + 1] == "?" then header_length(source, index)
          elsif character == "{" then (source.index("}", index) || (source.length - 1)) - index + 1
          elsif character == "[" then class_length(source, index)
          else 1
          end
        end

        # How long the escape at `index` of `source` is: `\\` and its character, with the argument some take.
        def escape_length(source, index)
          kind = source[index + 1].to_s
          opening = source[index + 2]
          closing = ESCAPE_CLOSING[opening]
          if closing && "xupPkg".include?(kind) && !kind.empty?
            (source.index(closing, index + 3) || (source.length - 1)) - index + 1
          elsif ESCAPE_DIGITS[kind]
            digits = source[index + 2, ESCAPE_DIGITS[kind]].to_s[/\A\h*/]
            2 + digits.length
          elsif kind == "c" then 3
          elsif %w[C M].include?(kind) && opening == "-" then 4
          else 2
          end
        end

        # How long the group header at `index` of `source` is: `(?:`, `(?i-m:`, `(?<name>`, `(?=`, `(?#...)`.
        def header_length(source, index)
          kind = source[index + 2]
          closing = if kind == "#" then ")"
                    elsif kind == "<" && !"=!".include?(source[index + 3].to_s) then ">"
                    elsif kind == "'" then "'"
                    end
          return (source.index(closing, index + 3) || (source.length - 1)) - index + 1 if closing

          length = 2
          length += 1 while source[index + length].to_s.match?(/[a-zA-Z\-<]/)
          length + 1
        end

        # How long the class at `index` of `source` is, to its closing `]`, past escapes and the classes it nests.
        def class_length(source, index)
          depth = 0
          position = index
          while position < source.length
            character = source[position]
            if character == "\\"
              position += 2
              next
            end
            depth += 1 if character == "["
            depth -= 1 if character == "]" && position > index + 1
            return position - index + 1 if depth.zero?

            position += 1
          end
          source.length - index
        end
      end
    end
  end
end
