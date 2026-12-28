# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # Text as the reader trims and quotes it.
        module Text
          # Leading Unicode white space.
          LEADING = /\A[[:space:]]+/

          # Trailing Unicode white space.
          TRAILING = /[[:space:]]+\z/

          module_function

          # `text` without Unicode white space at either end.
          def trim(text)
            trim_start(text).sub(TRAILING, "")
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
