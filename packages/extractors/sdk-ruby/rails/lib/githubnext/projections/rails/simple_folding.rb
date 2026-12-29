# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      # Case-insensitive inflection rules folded as the Rust reader's `(?i)` folded them: each character by itself
      # (Unicode's simple case folding), so "strasse" never matches "straße", nor "ß" "ss". Ruby folds case fully, a run
      # of letters (or one repeated a fixed number of times) as one, so a rule matches each letter as a class of its own
      # (`SIMPLE_LETTER`), and a character that folds to several (`ß`, `ﬁ`) as the characters that fold one for one
      # with it, case-sensitively (`SIMPLE_MULTIPLE`).
      module SimpleFolding
        module_function

        # The letters and marks, which fold.
        FOLDING = /[\p{L}\p{M}]/
        # A letter, or a class, matched by itself: the empty group keeps Ruby from folding it with its neighbors, or
        # with itself repeated (`s{2}` as "ß").
        SIMPLE_LETTER = "(?:(?:)[%s])"
        # The characters that fold one for one with one that folds to several, matched case-sensitively.
        SIMPLE_MULTIPLE = "(?-i:[%s])"
        # The last character of the Basic Multilingual Plane, past which no character folds to several.
        LAST_FOLDING = 0xFFFF
        # The surrogates, which are no characters of their own.
        SURROGATES = (0xD800..0xDFFF)
        # How long the escapes that take an argument are, before it: `\x41`, `\u00df`, `\p{L}`, `\k<name>`, `\cA`.
        ESCAPE_DIGITS = {"x" => 2, "u" => 4}.freeze
        # The closing character of an escape's or a group name's argument, by its opening one.
        ESCAPE_CLOSING = {"{" => "}", "<" => ">", "'" => "'"}.freeze

        # `source`, a case-insensitive pattern, folding case as the Rust reader did (`FOLDING`): each letter outside a
        # class its own class, a class that may hold a character folding to several matching it one for one, and
        # escapes, group headers and counts as written.
        def pattern(source)
          result = +""
          index = 0
          while index < source.length
            character = source[index]
            length = if character == "\\" then escape_length(source, index)
                     elsif character == "(" && source[index + 1] == "?" then header_length(source, index)
                     elsif character == "{" then (source.index("}", index) || (source.length - 1)) - index + 1
                     elsif character == "[" then class_length(source, index)
                     else 1
                     end
            result << folded(source[index, length])
            index += length
          end
          result
        end

        # One token of a pattern (`pattern`), folding as the Rust reader did.
        def folded(token)
          if token.length == 1 && token.match?(FOLDING) then simple_letter(token)
          elsif token.start_with?("[") && !token.start_with?("[^") then simple_class(token)
          else token
          end
        end

        def simple_letter(letter)
          if multiple_fold?(letter) then format(SIMPLE_MULTIPLE, simple_partners(letter).join)
          else format(SIMPLE_LETTER, letter)
          end
        end

        # A class, with each character in it that folds to several (and isn't the end of a range) matched one for one.
        def simple_class(klass)
          multiple = klass.each_char.with_index.select do |character, index|
            multiple_fold?(character) && klass[index - 1] != "\\" && klass[index - 1] != "-" && klass[index + 1] != "-"
          end
          return format(SIMPLE_LETTER, klass[1...-1]) if multiple.empty?

          rest = klass.dup
          multiple.reverse_each { |_, index| rest[index] = "" }
          partners = format(SIMPLE_MULTIPLE, multiple.flat_map { |character, _| simple_partners(character) }.uniq.join)
          if rest == "[]" then partners
          else "(?:#{format(SIMPLE_LETTER, rest[1...-1])}|#{partners})"
          end
        end

        def multiple_fold?(character)
          character.downcase(:fold).length > 1
        end

        # The characters that fold one for one with `character`, which folds to several: itself and those sharing its
        # lowercase (`ß` and `ẞ`).
        def simple_partners(character)
          SimpleFolding.multiple_folds.fetch(simple_lowercase(character), [character])
        end

        def multiple_folds
          @multiple_folds ||= (0..LAST_FOLDING).filter_map do |code|
            next if SURROGATES.cover?(code)

            character = code.chr(Encoding::UTF_8)
            character if character.downcase(:fold).length > 1
          end.group_by { |character| simple_lowercase(character) }.freeze
        end

        def simple_lowercase(character)
          lower = character.downcase
          lower.length == 1 ? lower : character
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
