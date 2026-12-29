# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      # English singular and plural forms as Rails computes them: ActiveSupport's default inflection rules, plus the
      # `irregular`, `uncountable`, `plural` and `singular` rules an application adds in an initializer. Rules apply
      # newest first, as ActiveSupport applies them.
      #
      # The default rules are ActiveSupport's (`activesupport/lib/active_support/inflections.rb`), used under its
      # license:
      #
      # Copyright (c) 2005-2022 David Heinemeier Hansson
      #
      # Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
      # documentation files (the "Software"), to deal in the Software without restriction, including without limitation
      # the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and
      # to permit persons to whom the Software is furnished to do so, subject to the following conditions:
      #
      # The above copyright notice and this permission notice shall be included in all copies or substantial portions of
      # the Software.
      #
      # THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO
      # THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
      # AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
      # CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
      # IN THE SOFTWARE.
      class Inflections
        # ActiveSupport's plural rules, oldest first: a pattern and its replacement (`\1` its first group).
        PLURALS = [
          ['\z', "s"], ['s\z', "s"], ['\A(ax|test)is\z', '\1es'], ['(octop|vir)us\z', '\1i'], ['(octop|vir)i\z', '\1i'],
          ['(alias|status)\z', '\1es'], ['(bu)s\z', '\1ses'], ['(buffal|tomat)o\z', '\1oes'], ['([ti])um\z', '\1a'],
          ['([ti])a\z', '\1a'], ['sis\z', "ses"], ['(?:([^f])fe|([lr])f)\z', '\1\2ves'], ['(hive)\z', '\1s'],
          ['([^aeiouy]|qu)y\z', '\1ies'], ['(x|ch|ss|sh)\z', '\1es'], ['(matr|vert|ind)(?:ix|ex)\z', '\1ices'],
          ['\A(m|l)ouse\z', '\1ice'], ['\A(m|l)ice\z', '\1ice'], ['\A(ox)\z', '\1en'], ['\A(oxen)\z', '\1'],
          ['(quiz)\z', '\1zes']
        ].freeze

        # ActiveSupport's singular rules, oldest first.
        SINGULARS = [
          ['s\z', ""], ['(ss)\z', '\1'], ['(n)ews\z', '\1ews'], ['([ti])a\z', '\1um'],
          ['((a)naly|(b)a|(d)iagno|(p)arenthe|(p)rogno|(s)ynop|(t)he)(sis|ses)\z', '\1sis'], ['(\Aanaly)(sis|ses)\z', '\1sis'],
          ['([^f])ves\z', '\1fe'], ['(hive)s\z', '\1'], ['(tive)s\z', '\1'], ['([lr])ves\z', '\1f'],
          ['([^aeiouy]|qu)ies\z', '\1y'], ['(s)eries\z', '\1eries'], ['(m)ovies\z', '\1ovie'], ['(x|ch|ss|sh)es\z', '\1'],
          ['\A(m|l)ice\z', '\1ouse'], ['(bus)(es)?\z', '\1'], ['(o)es\z', '\1'], ['(shoe)s\z', '\1'],
          ['(cris|test)(is|es)\z', '\1is'], ['\A(a)x[ie]s\z', '\1xis'], ['(octop|vir)(us|i)\z', '\1us'],
          ['(alias|status)(es)?\z', '\1'], ['\A(ox)en', '\1'], ['(vert|ind)ices\z', '\1ex'], ['(matr)ices\z', '\1ix'],
          ['(quiz)zes\z', '\1'], ['(database)s\z', '\1']
        ].freeze

        # ActiveSupport's irregular words: singular and plural.
        IRREGULARS = [%w[person people], %w[man men], %w[child children], %w[sex sexes], %w[move moves],
                      %w[zombie zombies]].freeze

        # ActiveSupport's uncountable words.
        UNCOUNTABLES = %w[equipment information rice money species series fish sheep jeans police].freeze

        # What a pattern written in Ruby (`plural /.../`) may hold that the reader doesn't read: lookarounds, atomic
        # groups, backreferences, possessive quantifiers and Ruby's own escapes.
        UNREADABLE = /\(\?<?[=!]|\(\?>|\(\?\(|\\[1-9]|\\k<|[*+?}]\+|\\[hHGKXR]/

        # How the Rust reader's regular expressions read `\w`, `\d`, `\s` and `\b`: by Unicode, where Ruby's read ASCII;
        # its POSIX classes (`[[:alpha:]]`) read ASCII, where Ruby's read Unicode. A rule compiles with `(?a)`, so
        # POSIX classes are ASCII, and each of these escapes as its Unicode form, so a word such as "cafés" inflects,
        # and so is named, as it did.
        UNICODE_WORD = "\\p{Alphabetic}\\p{M}\\p{Nd}\\p{Pc}\\p{Join_Control}"
        UNICODE_ESCAPES = {
          "w" => "[#{UNICODE_WORD}]", "W" => "[^#{UNICODE_WORD}]", "d" => "\\p{Nd}", "D" => "\\P{Nd}",
          "s" => "\\p{White_Space}", "S" => "\\P{White_Space}"
        }.freeze
        # Outside a character class only, where `\b` is a word boundary rather than a backspace.
        UNICODE_BOUNDARIES = {"b" => "(?u:\\b)", "B" => "(?u:\\B)"}.freeze

        # How long, in seconds, one of an application's own `plural` or `singular` rules may take to match one word.
        # ActiveSupport's rules match in microseconds, and the Rust reader's regular expressions in linear time; a rule
        # that takes longer backtracks without end, so it is unread from then on rather than stall the extraction.
        RULE_TIMEOUT = 0.1

        # The application rules it couldn't read, as written: those it doesn't read, and those that took longer than
        # `RULE_TIMEOUT` to match a word, from then on.
        attr_reader :unread

        def initialize
          @plurals = PLURALS.map { |pattern, replacement| [rule(pattern), replacement(replacement)] }
          @singulars = SINGULARS.map { |pattern, replacement| [rule(pattern), replacement(replacement)] }
          @uncountables = []
          @unread = []
          IRREGULARS.each { |singular, plural| irregular(singular, plural) }
          UNCOUNTABLES.each { |word| uncountable(word) }
        end

        # Adds an irregular word, as ActiveSupport's `irregular` does.
        def irregular(singular, plural)
          @uncountables.reject! { |word| word == singular || word == plural }
          s0, srest = split_first(singular)
          p0, prest = split_first(plural)
          if s0.tr("A-Z", "a-z") == p0.tr("A-Z", "a-z")
            pattern = ->(first, rest) { rule("(#{Regexp.escape(first)})#{Regexp.escape(rest)}\\z") }
            @plurals << [pattern.call(s0, srest), [1, prest]] << [pattern.call(p0, prest), [1, prest]]
            @singulars << [pattern.call(s0, srest), [1, srest]] << [pattern.call(p0, prest), [1, srest]]
          else
            whole = ->(first, rest) { rule("#{Regexp.escape(first)}#{Regexp.escape(rest)}\\z") }
            @plurals << [whole.call(s0, srest), [plural]] << [whole.call(p0, prest), [plural]]
            @singulars << [whole.call(s0, srest), [singular]] << [whole.call(p0, prest), [singular]]
          end
          self
        end

        # Adds an uncountable word.
        def uncountable(word)
          @uncountables << word.downcase
          self
        end

        # Calls the block with each rule, as written, that becomes unread after `read`: one that took longer than
        # `RULE_TIMEOUT` to match a word. Answers the inflections.
        def on_unread(&block)
          @on_unread = block
          self
        end

        def pluralize(word)
          apply(word, @plurals)
        end

        def singularize(word)
          apply(word, @singulars)
        end

        # Adds the rules of an initializer's `ActiveSupport::Inflector.inflections` blocks, given as its statements
        # (`Ruby.parse`): `irregular`, `uncountable`, and `plural` and `singular` with a string or a regular expression
        # the reader reads. Anything else is kept in `unread`.
        def read(statements)
          statements.each do |statement|
            call = statement.is_a?(Ruby::Expr) ? statement.as_call : nil
            next unless call&.block && call.name == "inflections"

            param = call.block.params.first.to_s
            call.block.body.each { |rule| read_rule(rule, param) }
          end
          self
        end

        private

        def rule(pattern, timeout: nil)
          compiled(unicode(pattern), Regexp::IGNORECASE, timeout:)
        end

        # `source` compiled without the warning a Unicode word's overlapping properties give (a letter is alphabetic,
        # and some marks are too), which would reach the run's log; matching for at most `timeout` seconds, when given.
        def compiled(source, options, timeout: nil)
          verbose = $VERBOSE
          $VERBOSE = nil
          Regexp.new(source, options, timeout:)
        ensure
          $VERBOSE = verbose
        end

        # `source` as the Rust reader read it (UNICODE_ESCAPES), ASCII POSIX classes and all.
        def unicode(source)
          result = +"(?a)"
          index = 0
          depth = 0
          while index < source.length
            character = source[index]
            if character == "\\" && index + 1 < source.length
              escaped = source[index + 1]
              result << (UNICODE_ESCAPES[escaped] || (depth.zero? && UNICODE_BOUNDARIES[escaped]) || "\\#{escaped}")
              index += 2
              next
            end
            depth += 1 if character == "["
            depth -= 1 if character == "]" && depth.positive?
            result << character
            index += 1
          end
          result
        end

        # A replacement as its parts: text, and the numbers of the groups it holds (`\1`).
        def replacement(text)
          parts = []
          text.scan(/\\(\d)|([^\\]+|\\)/) { |group, literal| parts << (group ? group.to_i : literal) }
          parts
        end

        def split_first(word)
          [word[0].to_s, word[1..].to_s]
        end

        def uncountable?(word)
          lower = word.downcase
          @uncountables.any? do |candidate|
            next false unless lower.end_with?(candidate)

            before = lower[0, lower.length - candidate.length][-1]
            before.nil? || !before.match?(/[[:alnum:]_]/)
          end
        end

        def apply(word, rules)
          return word if word.empty? || uncountable?(word)

          rules.reverse_each do |pattern, parts, text|
            match = matched(pattern, word, text)
            next unless match

            replaced = parts.map { |part| part.is_a?(Integer) ? match[part].to_s : part }.join
            return "#{match.pre_match}#{replaced}#{match.post_match}"
          end
          word
        ensure
          forget_timed_out(rules)
        end

        # `pattern`'s match of `word`, or nil; nil too when the application's rule `text` takes longer than
        # `RULE_TIMEOUT`, which is then forgotten.
        def matched(pattern, word, text)
          pattern.match(word)
        rescue Regexp::TimeoutError
          (@timed_out ||= []) << [pattern, text]
          nil
        end

        # Each rule of `rules` that timed out, removed and unread from then on.
        def forget_timed_out(rules)
          return unless @timed_out

          @timed_out.each do |pattern, text|
            rules.reject! { |candidate, _| candidate.equal?(pattern) }
            @unread << text
            @on_unread&.call(text)
          end
          @timed_out = nil
        end

        def read_rule(statement, param)
          if !statement.is_a?(Ruby::Expr) || param.empty?
            @unread << statement.text if statement.is_a?(Ruby::Other)
            return
          end
          call = statement.as_call
          return @unread << statement.text unless call&.receiver && call.receiver.text == param

          @unread << statement.text unless rule_read?(call, statement.text)
        end

        def rule_read?(call, text)
          args = call.positional
          case call.name
          when "irregular" then irregular_read?(args)
          when "uncountable" then uncountable_read?(args)
          when "plural", "singular" then args.length == 2 && custom(call.name, *args, text)
          when "acronym", "human" then true
          else false
          end
        end

        def irregular_read?(args)
          return false unless args.length == 2 && args.all?(&:name)

          irregular(args[0].name, args[1].name)
          true
        end

        def uncountable_read?(args)
          words = args.map(&:names)
          return false if words.include?(nil)

          words.flatten.each { |word| uncountable(word) }
          true
        end

        # A `plural` or `singular` rule, written as `text`: its pattern a regular expression or a string, its replacement
        # a string. It matches for at most `RULE_TIMEOUT`.
        def custom(name, pattern, replacement, text)
          replaced = replacement.string
          return false unless replaced

          regex = case pattern.kind
                  when :regex then written(pattern)
                  when :str
                    return false if pattern.interpolated

                    @uncountables.reject! { |word| word == pattern.value }
                    rule("\\A#{Regexp.escape(pattern.value)}\\z", timeout: RULE_TIMEOUT)
                  end
          return false unless regex

          parts = []
          replaced.scan(/\\(\d)|([^\\]+|\\)/) { |group, literal| parts << (group ? group.to_i : literal) }
          (name == "plural" ? @plurals : @singulars) << [regex, parts, text]
          true
        end

        # A regular expression as written in Ruby, read with `^`, `$`, `\A` and `\Z` at the ends of the word alone; nil
        # when it holds what the reader doesn't read.
        def written(pattern)
          source = pattern.value
          return nil if source.match?(UNREADABLE)

          flags = pattern.text[((pattern.text.rindex("/") || -1) + 1)..].to_s
          compiled(unicode(anchored(source)), flags.include?("i") ? Regexp::IGNORECASE : 0, timeout: RULE_TIMEOUT)
        rescue RegexpError
          nil
        end

        # `source` with `^` and `\A` as the start of the word, and `$` and `\Z` as its end.
        def anchored(source)
          result = +""
          index = 0
          klass = false
          while index < source.length
            character = source[index]
            if character == "\\"
              escaped = source[index + 1].to_s
              result << ({"A" => "\\A", "Z" => "\\z"}[escaped] || "\\#{escaped}")
              index += 2
              next
            end
            klass = true if character == "["
            klass = false if character == "]"
            result << if klass then character
                      elsif character == "^" then "\\A"
                      elsif character == "$" then "\\z"
                      else character
                      end
            index += 1
          end
          result
        end
      end
    end
  end
end
