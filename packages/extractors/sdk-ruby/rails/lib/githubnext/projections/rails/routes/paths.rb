# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # Paths and names as ActionDispatch's `Mapper` normalizes and joins them, and what identifies a `constraints`
        # block.
        module Paths
          # Repeated slashes.
          SQUEEZE = %r{/+}
          # A slash before optional segments, which goes after their opening parentheses.
          OPTIONAL_SLASH = %r{/(\(+)/?}
          # The opening parentheses of a path's first optional segment, before its slash.
          LEADING_OPTIONAL = %r{\A(\(+)/}
          # A path made only of optional segments: Rails' `\A(\(+[^)]+\))(\(+/:[^)]+\))*\Z`, its first `\(+[^)]+` written
          # `\([^)]+`, which matches the same text (`[^)]` takes a `(`) without trying each split of a run of `(`.
          ALL_OPTIONAL = %r{\A(\([^)]+\))(\(+/:[^)]+\))*\z}
          # What ends the head of a constraint object as written: white space, or its arguments or block.
          HEAD_END = /[[:space:](){]/

          module_function

          # `ActionDispatch::Routing::Mapper.normalize_path`: one leading slash, no repeated or trailing ones, and `/(`
          # turned into `(/`, except that a path made only of optional segments keeps its leading `/`.
          def normalize_path(path)
            path = "/#{path}".gsub(SQUEEZE, "/")
            path = path.chop if path != "/" && path.end_with?("/")
            path = path.gsub(OPTIONAL_SLASH, '\1/')
            return path.sub(LEADING_OPTIONAL, '/\1') if ALL_OPTIONAL.match?(path)

            path
          end

          # `Mapper.normalize_name`: a path as a route name segment.
          def normalize_name(name)
            normalize_path(name)[1..].tr("/", "_")
          end

          def join_path(parent, child)
            normalize_path("#{parent}/#{child}")
          end

          def join_name(parent, child)
            parent ? "#{parent}_#{child}" : child
          end

          # A `constraints` block's (`keyed`) identity: the keys it constrains, sorted, then each constraint object or
          # lambda as written up to its arguments or block (`AdminConstraint.new`, `lambda`), so changing a value
          # modifies the block rather than replacing it, and adding another block doesn't renumber it. Other blocks
          # have none.
          def identity(constraints, keyed)
            return nil unless keyed

            keys = constraints.filter_map(&:key).sort.uniq
            objects = constraints.reject(&:key).map do |constraint|
              # Grouping parentheses, `((AdminConstraint.new(role: :admin)))`, aren't part of the object.
              text = Text.trim(constraint.text).sub(/\A[[:space:](]+/, "")
              head = text.split(HEAD_END, 2).first.to_s
              head.empty? ? Text.trim(constraint.text) : head
            end
            (keys + objects).join(", ")
          end
        end
      end
    end
  end
end
