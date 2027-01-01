# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # CREATE VIEW, CREATE EXTENSION, CREATE TYPE and CREATE INDEX.
            module Definitions
              private

              def create_view(or_replace)
                keyword("SECURE")
                materialized = keyword("MATERIALIZED")
                expect_keyword("VIEW")
                if_not_exists = keywords("IF", "NOT", "EXISTS")
                name = object_name
                if_not_exists ||= keywords("IF", "NOT", "EXISTS")
                keywords("COPY", "GRANTS")
                view_columns
                keywords("COPY", "GRANTS")
                options("WITH")
                if keyword("CLUSTER")
                  expect_keyword("BY")
                  parenthesized_identifiers(optional: true)
                end
                expect_keyword("AS")
                query
                Ast::CreateView.new(name:, materialized:, or_replace:, if_not_exists:)
              end

              def view_columns
                return unless consume(:lparen)
                return if consume(:rparen)

                comma_separated do
                  identifier
                  nil while column_option
                end
                expect(:rparen)
              end

              # `WITH (key = value, ...)` and similar: the options' count; none without the keyword.
              def options(word)
                return [] unless keyword(word)

                expect(:lparen)
                found = comma_separated0(:rparen) { sql_option }
                expect(:rparen)
                found
              end

              def sql_option
                name = [identifier]
                name << identifier while consume(:period)
                key = Ast::ObjectName.new(parts: name)
                return key if dialect.postgres? && %i[comma rparen].include?(peek&.type)

                expect(:eq)
                [key, expr]
              end

              def create_extension
                keywords("IF", "NOT", "EXISTS")
                name = identifier
                keyword("WITH")
                seen = []
                while (word = one_of("SCHEMA", "VERSION", "CASCADE"))
                  fail!("#{word} specified more than once") if seen.include?(word)

                  seen << word
                  identifier unless word == "CASCADE"
                end
                Ast::CreateExtension.new(name: name.value)
              end

              def create_type
                name = object_name
                return Ast::Other.new(kind: "CREATE TYPE") unless keyword("AS")
                return Ast::Other.new(kind: "CREATE TYPE") unless keyword("ENUM")

                expect(:lparen)
                labels = comma_separated0(:rparen) { identifier }
                expect(:rparen)
                Ast::CreateEnum.new(name:, labels: labels.map(&:value))
              end

              def create_index(unique)
                keyword("CONCURRENTLY")
                keyword("ASYNC")
                if_not_exists = keywords("IF", "NOT", "EXISTS")
                using = nil
                name = nil
                if if_not_exists || !keyword("ON")
                  name = object_name
                  using = optional_index_type
                  expect_keyword("ON")
                end
                table_name = object_name
                using = optional_index_type || using
                columns = index_columns
                include = []
                if keyword("INCLUDE")
                  expect(:lparen)
                  include = comma_separated { identifier }
                  expect(:rparen)
                end
                nulls_distinct = nil
                if keyword("NULLS")
                  negated = keyword("NOT")
                  expect_keyword("DISTINCT")
                  nulls_distinct = !negated
                end
                if dialect.postgres? && keyword("WITH")
                  expect(:lparen)
                  comma_separated { expr }
                  expect(:rparen)
                end
                predicate = keyword("WHERE") ? expr : nil
                index_options
                index_alter_options
                Ast::CreateIndex.new(name:, table_name:, unique:, if_not_exists:, using:, columns:, include:,
                                     predicate:, nulls_distinct:)
              end

              # MySQL's `ALGORITHM = INPLACE` and `LOCK = NONE` after an index.
              def index_alter_options
                loop do
                  if keyword("ALGORITHM")
                    consume(:eq)
                    one_of("DEFAULT", "INSTANT", "INPLACE", "COPY") || fail!
                  elsif keyword("LOCK")
                    consume(:eq)
                    one_of("DEFAULT", "NONE", "SHARED", "EXCLUSIVE") || fail!
                  else
                    break
                  end
                end
              end

              def optional_index_type
                return nil unless keyword("USING")

                word = peek&.keyword
                if INDEX_TYPES.key?(word)
                  advance
                  return INDEX_TYPES.fetch(word)
                end
                identifier.to_s
              end

              def index_options
                loop do
                  if optional_index_type
                    next
                  elsif keyword("COMMENT")
                    literal_string
                  else
                    break
                  end
                end
              end

              # A parenthesized list of a key's or index's columns.
              def index_columns
                expect(:lparen)
                columns = comma_separated { index_column }
                expect(:rparen)
                columns
              end

              def index_column
                expression = expr
                operator_class = nil
                unless %w[ASC DESC NULLS WITH].include?(peek&.keyword)
                  operator_class = maybe { object_name }
                end
                order = one_of("ASC", "DESC")
                nulls_first = if keywords("NULLS", "FIRST") then true
                              elsif keywords("NULLS", "LAST") then false
                              end
                Ast::IndexColumn.new(expr: expression, operator_class:, order:, nulls_first:)
              end
            end
          end
        end
      end
    end
  end
end
