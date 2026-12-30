# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # CREATE VIEW, CREATE TYPE, CREATE EXTENSION and COMMENT ON.
          class Applier
            private

            def create_view(view)
              at = @tokens.find_keyword(0, @tokens.length, "AS")
              return false unless at

              finish = @tokens.length
              finish -= 1 while finish > at + 1 && (@tokens.keyword?(finish - 1, "DATA") || @tokens.keyword?(finish - 1, "NO"))
              finish = finish < @tokens.length && @tokens.keyword?(finish - 1, "WITH") ? finish - 1 : @tokens.length
              definition = @tokens.text(at + 1, finish - 1).gsub(/\A\p{White_Space}+|\p{White_Space}+\z/, "")
              data = {"definition" => definition}
              data["materialized"] = true if view.materialized
              view_name = name(view.name)
              if find(view_name)
                return true if view.if_not_exists

                drop_table(view_name)
              end
              @tables << Ddl::Table.new(name: view_name, line: @tokens.line, view: true, columns: [], constraints: [],
                                        data: Ddl.sorted(data), settings: [], case_insensitive: false)
              true
            end

            def create_enum(create)
              enum_name = Ddl.object(create.name)
              @enums.reject! { |item| item.name == enum_name }
              data = {"values" => create.labels}
              namespace = enum_namespace(create.name)
              data["namespace"] = namespace if namespace
              @enums << Ddl::Named.new(name: enum_name, line: @tokens.line, data: Ddl.sorted(data))
              true
            end

            # The namespace (schema) an enum type's name puts it in, from its identifiers: none for an unqualified
            # name, or one in PostgreSQL's `public` or SQL Server's `dbo`.
            def enum_namespace(object)
              parts = object.parts.map(&:value)
              schema = parts[...-1]
              case schema.length
              when 0 then nil
              when 1 then %w[public dbo].include?(schema.first) ? nil : schema.first
              else schema.map { |part| Ddl.quoted(part) }.join(".")
              end
            end

            def create_extension(extension)
              unless @extensions.any? { |item| item.name == extension.name }
                @extensions << Ddl::Named.new(name: extension.name, line: @tokens.line, data: {})
              end
              true
            end

            def comment(comment)
              case comment.object_type
              when "TABLE", "VIEW", "MATERIALIZED VIEW"
                table_name = name(comment.object_name)
                return true if excluded?(table_name)

                target = table(table_name)
                return false unless target

                target.data = Ddl.sorted(target.data.merge("comment" => comment.comment))
              when "COLUMN" then return comment_column(comment)
              when "INDEX"
                found = index_named(name(comment.object_name), nil)
                return false unless found

                constraint = @tables[found[0]].constraints[found[1]]
                constraint.data = Ddl.sorted(constraint.data.merge("comment" => comment.comment))
              end
              true
            end

            def comment_column(comment)
              *table_parts, column_name = comment.object_name.parts
              return false if column_name.nil?

              table_name = name(Ast::ObjectName.new(parts: table_parts))
              return true if excluded?(table_name)

              column = table(table_name)&.column(column_name.value)
              return false unless column

              column.options = Ddl.sorted(column.options.merge("comment" => comment.comment))
              true
            end
          end
        end
      end
    end
  end
end
