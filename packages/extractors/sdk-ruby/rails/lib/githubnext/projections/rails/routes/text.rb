# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # Text as the reader trims and quotes it.
        module Text
          # Leading Unicode white space.
          LEADING = /\A[[:space:]]+/

          # A character that isn't Unicode white space.
          VISIBLE = /[^[:space:]]/

          module_function

          # `text` without Unicode white space at either end.
          def trim(text)
            trimmed = trim_start(text)
            # Its last character that isn't white space, found from the end, rather than a pattern for the white space
            # after it, which would retry each run of it from every position.
            last = trimmed.rindex(VISIBLE)
            last ? trimmed[0..last] : ""
          end

          # `text` without Unicode white space at its start.
          def trim_start(text)
            text.sub(LEADING, "")
          end

          # `text` as a Ruby string literal in double quotes, as a routing call's literal argument is written.
          def quoted(text)
            text.inspect
          end
        end
      end
    end
  end
end
