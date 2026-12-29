# frozen_string_literal: true

require_relative "regexp_tokens"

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
        # A group header that sets flags: `(?i)`, `(?-i:`, `(?im-x:`, and `(?:`, which sets none.
        INLINE_FLAGS = /\A\(\?([imx]*)(?:-([imx]*))?([:)])\z/

        # `source`, a pattern, folding case as the Rust reader did (`FOLDING`) wherever it is case-insensitive: all of
        # it when `insensitive` (a trailing `/i`), and within an inline `(?i:…)` group or after `(?i)`, until `(?-i)`
        # or the group's end, as the Rust reader's regular expressions read those flags. There each letter outside a
        # class is its own class, and a class that may hold a character folding to several matches it one for one;
        # escapes, group headers and counts stay as written, and so does every case-sensitive part. A `\x` or `\u`
        # escape is the code point it names throughout (`RegexpTokens.code_points`), so an escaped letter folds as the
        # letter does.
        def pattern(source, insensitive: true)
          result = +""
          outer = []
          index = 0
          while index < source.length
            length = RegexpTokens.length(source, index)
            token = RegexpTokens.code_points(source[index, length])
            result << (insensitive ? folded(token) : token)
            insensitive = scoped(token, insensitive, outer)
            index += length
          end
          result
        end

        # Whether the pattern is case-insensitive after `token`, which may open a group (whose start `outer` keeps),
        # close one (restoring it) or set the flag (`(?i)`, `(?-i:`).
        def scoped(token, insensitive, outer)
          flags = token.match(INLINE_FLAGS)
          if flags
            outer << insensitive if flags[3] == ":"
            flagged(flags, insensitive)
          elsif token == ")"
            outer.empty? ? insensitive : outer.pop
          else
            outer << insensitive if token == "(" || (token.start_with?("(?") && !token.end_with?(")"))
            insensitive
          end
        end

        # Whether the flags a group header sets (`INLINE_FLAGS`) leave the pattern case-insensitive.
        def flagged(flags, insensitive)
          if flags[1].include?("i") then true
          elsif flags[2].to_s.include?("i") then false
          else insensitive
          end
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
      end
    end
  end
end
