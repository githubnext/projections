# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # FROM: tables, joins, derived tables and their aliases.
            module Queries
              private

              def from_clause
                comma_separated { table_with_joins }
              end

              JOINS = [%w[JOIN], %w[INNER JOIN], %w[LEFT JOIN], %w[LEFT OUTER JOIN], %w[RIGHT JOIN],
                       %w[RIGHT OUTER JOIN], %w[FULL JOIN], %w[FULL OUTER JOIN]].freeze

              def table_with_joins
                table_factor
                loop do
                  if keywords("CROSS", "JOIN")
                    table_factor
                  elsif dialect.mysql? && keyword("STRAIGHT_JOIN")
                    table_factor
                    join_constraint
                  else
                    natural = keyword("NATURAL")
                    join = JOINS.find { |words| keywords(*words) }
                    unless join
                      fail!("expected a JOIN after NATURAL") if natural
                      break
                    end
                    table_factor
                    join_constraint unless natural
                  end
                end
              end

              # A join's `ON` or `USING`, or neither, as sqlparser reads one (MySQL's and SQLite's `a JOIN b`, a cross
              # join); a `NATURAL` join takes none.
              def join_constraint
                if keyword("ON")
                  expr
                elsif keyword("USING")
                  parenthesized_identifiers
                end
              end

              def table_factor
                lateral = keyword("LATERAL")
                if consume(:lparen)
                  if subquery_start? || peek_is?(:lparen) && maybe { lookahead_query }
                    query
                  else
                    fail!("expected a subquery after LATERAL") if lateral
                    table_with_joins
                  end
                  expect(:rparen)
                  table_alias
                  return
                end
                keyword("ONLY") if dialect.postgres?
                object_name
                if consume(:lparen)
                  comma_separated0(:rparen) { function_argument }
                  expect(:rparen)
                  keywords("WITH", "ORDINALITY")
                end
                table_alias
              end

              # Whether a parenthesized query follows, read and given back.
              def lookahead_query
                start = @index
                query
                @index = start
                true
              end

              def table_alias
                if keyword("AS")
                  identifier
                else
                  token = peek
                  return unless token
                  return unless token.word? || (token.type == :string && !dialect.postgres?)
                  return if token.word? && table_alias_reserved?(token)

                  advance
                end
                parenthesized_identifiers(optional: true) if peek_is?(:lparen)
              end

              def table_alias_reserved?(token)
                return false if token.quote

                word = token.keyword
                return false if dialect.postgres? && POSTGRES_TABLE_ALIAS_EXCLUSIONS.include?(word)
                return true if dialect.mysql? && MYSQL_RESERVED_FOR_TABLE_ALIAS.include?(word)
                return true if dialect.sqlite? && (word == "INDEXED" || (word == "NOT" && peek_keyword?("INDEXED", 1)))

                RESERVED_FOR_TABLE_ALIAS.include?(word)
              end
            end
          end
        end
      end
    end
  end
end
