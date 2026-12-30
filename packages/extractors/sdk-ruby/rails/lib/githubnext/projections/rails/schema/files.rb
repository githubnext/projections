# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # Finding an application's schema files and inflections: the files stage's parts.
        module Files
          # Directories whose schema files describe other applications: tests' dummy apps, fixtures, vendored code.
          IGNORED = %w[test tests spec fixtures examples vendor node_modules tmp].freeze

          # The schema files discovered without `inputs.schema` or `inputs.schemas`, in either format, outside ignored
          # folders.
          DISCOVERED = %w[**/db/*schema.rb **/db/*structure.sql].freeze

          # The keywords that open a block whose statements may not run: an assignment inside one doesn't count.
          CONDITIONAL = %w[if unless case while until for def].freeze

          # The keywords that open a block whose statements run.
          UNCONDITIONAL = %w[class module begin].freeze

          module_function

          # Whether a schema file is SQL (`db/structure.sql`) rather than Ruby (`db/schema.rb`).
          def sql?(path)
            path.end_with?(".sql")
          end

          # The application root of a schema file (`web/` for `web/db/schema.rb` or `web/db/structure.sql`) and its
          # database's name (`""` for the primary database's, `queue` for `db/queue_schema.rb`); nil for any other
          # file.
          def schema_file(path)
            at = path.rindex("db/")
            return nil unless at

            root = path[...at]
            name = path[(at + 3)..]
            return nil unless root.empty? || root.end_with?("/")

            database = name.delete_suffix("schema.rb") if name.end_with?("schema.rb")
            database ||= name.delete_suffix("structure.sql") if name.end_with?("structure.sql")
            return nil if database.nil?
            return [root, ""] if database.empty?

            named = database.delete_suffix("_")
            return nil if named == database || named.include?("/") || named.empty?

            [root, named]
          end

          # The `config.active_record.schema_format` that `config/application.rb` assigns unconditionally: true for
          # `:sql`, false for `:ruby`, nil for neither. An assignment with a trailing `if` or `unless`, or inside an
          # `if`, `unless`, `case`, loop or method, may not run, so it doesn't count.
          def sql_format(application)
            # Whether each open block runs conditionally.
            blocks = []
            format = nil
            application.each_line.map(&:strip).reject { |line| line.start_with?("#") }.each do |line|
              word = line[/\A[[:alnum:]_]*/].to_s
              # `if ready then x end` opens and closes on one line.
              closed = line.end_with?(" end", ";end")
              if word == "end"
                blocks.pop
              elsif CONDITIONAL.include?(word) && !closed
                blocks.push(true)
              elsif UNCONDITIONAL.include?(word) && !closed
                blocks.push(false)
              elsif line.end_with?(" do") || (line.include?(" do |") && line.end_with?("|"))
                blocks.push(false)
              elsif !blocks.include?(true)
                assigned = assigned(line)
                format = assigned unless assigned.nil?
              end
            end
            format
          end

          # The format a line assigns to `config.active_record.schema_format`, or nil.
          def assigned(line)
            rest = line.delete_prefix("config.active_record.schema_format")
            return nil if rest == line

            value = rest.lstrip
            return nil unless value.start_with?("=")

            case value[1..].split("#").first.to_s.strip
            when ":sql" then true
            when ":ruby" then false
            end
          end

          def ignored?(path)
            path.split("/")[...-1].to_a.any? { |segment| IGNORED.include?(segment) }
          end
        end
      end
    end
  end
end
