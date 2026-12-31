# frozen_string_literal: true

module GitHubNext
  module Projections
    module ScopeGlob
      # How deep the runner's matcher nests a scope glob's regular expression
      # (packages/extractors/sdk/src/runner_globs.rs), for Parser. regex-syntax, its parser, counts a level for each
      # group, alternation, sequence of more than one item, repetition and bracketed class, and for a class's union of
      # more than one member. What the matcher writes for a token is how many items it adds to the sequence it's in and
      # how deep the deepest of them nests.
      module Nesting
        # The deepest a glob's regular expression may nest: regex-syntax's limit, which globset's regex compiler keeps.
        # A sequence, class or star inside alternatives nests a level more, so a glob within the alternatives' limit can
        # still nest past it (`{a{a{…},b},b}` does at 84 groups).
        MAX_NESTING = 250

        # What the runner's matcher writes for each token whose writing is fixed: `?` is `[^/]`, `*` is `[^/]*`, `**/`
        # is `(?:/?|.*/)`, `/**/` is `(?:/|/.*/)` and a trailing `/**` is `/` then `.*`.
        FIXED = {
          any: [1, 1],
          zero_or_more: [1, 2],
          recursive_prefix: [1, 4],
          recursive_zero_or_more: [1, 4],
          recursive_suffix: [2, 1]
        }.freeze

        module_function

        # What the runner's matcher writes for alternatives of `branches`: nothing when no branch writes anything, else
        # a group, holding an alternation of those that do when more than one does.
        def alternates(branches)
          parts = branches.filter_map { |branch| sequence(branch) }
          if parts.empty?
            [0, 0]
          elsif parts.length == 1
            [1, parts.first + 1]
          else
            [1, parts.max + 2]
          end
        end

        # `tokens`, unless the runner's matcher's regular expression for them, the sequence `(?-u)^…$`, nests deeper
        # than its parser takes.
        def checked(tokens)
          raise Unparsed if 1 + tokens.map { |token| written(token)[1] }.max.to_i > MAX_NESTING

          tokens
        end

        # What the runner's matcher writes for `token`: a literal is its UTF-8 bytes; a class is bracketed, and a union
        # of its members' bytes when more than one (a range writes its start's bytes and its end's, the last of one and
        # the first of the other a range); and alternatives are what their parser noted as it closed them.
        def written(token)
          case token.first
          when :literal then [token[1].bytesize, 0]
          when :class
            members = token[2].sum { |from, to| from == to ? from.bytesize : from.bytesize + to.bytesize - 1 }
            [1, members == 1 ? 1 : 2]
          when :alternates then token[2]
          else FIXED.fetch(token.first)
          end
        end

        # How deep `tokens` nest as the runner's matcher writes them in a sequence, a level more when that holds more
        # than one item, or nil when they write nothing.
        def sequence(tokens)
          items = tokens.sum { |token| written(token)[0] }
          nesting = tokens.map { |token| written(token)[1] }.max.to_i
          if items.zero?
            nil
          elsif items == 1
            nesting
          else
            nesting + 1
          end
        end
      end
      private_constant :Nesting
    end
  end
end
