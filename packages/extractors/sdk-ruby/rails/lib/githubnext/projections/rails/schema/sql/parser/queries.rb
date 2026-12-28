# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # Queries, as far as views, subqueries and `INSERT ... VALUES` write them: read to know they parse, and
            # kept as their text.
            module Queries
              # Keywords that end a select item where an alias without `AS` would be.
              RESERVED_FOR_COLUMN_ALIAS = %w[
                WITH EXPLAIN ANALYZE SELECT WHERE GROUP SORT HAVING ORDER TOP LATERAL VIEW LIMIT OFFSET FETCH UNION
                EXCEPT EXCLUDE INTERSECT MINUS CLUSTER DISTRIBUTE RETURNING VALUES FROM INTO END
              ].freeze

              # SQLite's keywords that end a select item where an alias would be.
              SQLITE_RESERVED_FOR_COLUMN_ALIAS = %w[
                SELECT WHERE GROUP HAVING ORDER LIMIT UNION EXCEPT INTERSECT RETURNING VALUES FROM INTO
              ].freeze

              # Keywords that end a table where an alias without `AS` would be.
              RESERVED_FOR_TABLE_ALIAS = %w[
                WITH EXPLAIN ANALYZE SELECT WHERE GROUP SORT HAVING ORDER PIVOT UNPIVOT TOP LATERAL VIEW LIMIT OFFSET
                FETCH UNION EXCEPT INTERSECT MINUS ON JOIN INNER CROSS FULL LEFT RIGHT NATURAL USING CLUSTER DISTRIBUTE
                GLOBAL ANTI SEMI RETURNING OUTPUT ASOF MATCH_CONDITION OUTER SET QUALIFY WINDOW END FOR PARTITION ARRAY
                PREWHERE SETTINGS FORMAT START CONNECT MATCH_RECOGNIZE SAMPLE TABLESAMPLE FROM OPEN
              ].freeze

              # MySQL's further keywords that end a table.
              MYSQL_RESERVED_FOR_TABLE_ALIAS = %w[USE IGNORE FORCE STRAIGHT_JOIN].freeze

              # The keywords PostgreSQL allows as a table's alias although they end one elsewhere.
              POSTGRES_TABLE_ALIAS_EXCLUSIONS = %w[CLUSTER DISTRIBUTE EXPLAIN MINUS SAMPLE SORT START TOP VIEW].freeze

              # Set operators and how tightly each binds.
              SET_OPERATORS = {"UNION" => 10, "EXCEPT" => 10, "MINUS" => 10, "INTERSECT" => 20}.freeze

              def query
                start = @index
                if keyword("WITH")
                  keyword("RECURSIVE")
                  comma_separated { common_table_expression }
                end
                fail!("data-changing queries aren't read") if %w[INSERT UPDATE DELETE MERGE].include?(peek&.keyword)

                query_body(0)
                order_by_clause
                limit_clause
                fetch_clause if keyword("FETCH")
                while keyword("FOR")
                  lock_clause
                end
                limit_clause
                Ast::Query.new(text: query_text(start))
              end

              private

              # A query's text, its tokens written back with a space between each but around `.`, inside parentheses
              # and before a comma: close to, if not always exactly, how sqlparser writes it.
              def query_text(start)
                text = +""
                @tokens[start...@index].each_with_index do |token, at|
                  glued = at.zero? || %i[period comma rparen].include?(token.type) ||
                          %i[period lparen].include?(@tokens[start + at - 1].type)
                  text << " " unless glued
                  text << token_text(token)
                end
                text
              end

              def token_text(token)
                case token.type
                when :word then ident(token).to_s
                when :string then "'#{Ast.escape_quoted(token.value, "'")}'"
                else token.value.to_s
                end
              end

              def common_table_expression
                identifier
                parenthesized_identifiers(optional: true)
                expect_keyword("AS")
                if dialect.postgres?
                  keyword("MATERIALIZED") || keywords("NOT", "MATERIALIZED")
                end
                expect(:lparen)
                query
                expect(:rparen)
              end

              def query_body(minimum)
                query_term
                loop do
                  operator = peek&.keyword
                  strength = SET_OPERATORS[operator]
                  break if strength.nil? || minimum >= strength

                  advance
                  one_of("ALL", "DISTINCT")
                  query_body(strength)
                end
              end

              def query_term
                if keyword("SELECT")
                  select
                elsif consume(:lparen)
                  query
                  expect(:rparen)
                elsif keyword("VALUES")
                  values_rows
                elsif keyword("TABLE")
                  object_name
                else
                  fail!("expected SELECT, VALUES, or a subquery in the query body")
                end
              end

              # `VALUES (...), (...)`: each row's expressions.
              def values_rows
                comma_separated do
                  keyword("ROW") if dialect.mysql?
                  expect(:lparen)
                  row = comma_separated0(:rparen) { expr }
                  expect(:rparen)
                  row
                end
              end

              def select
                if keyword("DISTINCT")
                  if dialect.postgres? && keyword("ON")
                    expect(:lparen)
                    comma_separated { expr }
                    expect(:rparen)
                  end
                else
                  keyword("ALL")
                end
                select_items unless select_end?
                from_clause if keyword("FROM")
                where_clause
                group_by_clause
                expr if keyword("HAVING")
                window_clause if keyword("WINDOW")
              end

              # Whether a `SELECT` without items ends here, as PostgreSQL allows.
              def select_end?
                dialect.postgres? && (peek.nil? || peek_is?(:rparen) || %w[FROM WHERE UNION EXCEPT INTERSECT ORDER
                                                                            LIMIT].include?(peek&.keyword))
              end

              def select_items
                comma_separated do
                  item = wildcard_expression
                  select_alias unless item.is_a?(Ast::Wildcard)
                end
              end

              def select_alias
                if keyword("AS")
                  token = advance
                  fail!("expected an alias") unless token&.word? || %i[string double_string].include?(token&.type)
                  return
                end
                token = peek
                return unless token

                if token.word?
                  advance unless column_alias_reserved?(token)
                elsif token.type == :string && !dialect.postgres?
                  advance
                elsif token.type == :double_string
                  advance
                end
              end

              def column_alias_reserved?(token)
                return false if token.quote

                reserved = dialect.sqlite? ? SQLITE_RESERVED_FOR_COLUMN_ALIAS : RESERVED_FOR_COLUMN_ALIAS
                reserved.include?(token.keyword)
              end

              def where_clause
                expr if keyword("WHERE")
              end

              def group_by_clause
                return unless keywords("GROUP", "BY")

                one_of("ALL", "DISTINCT")
                comma_separated { expr }
                keywords("WITH", "ROLLUP") if dialect.mysql?
              end

              def window_clause
                comma_separated do
                  identifier
                  expect_keyword("AS")
                  expect(:lparen)
                  window_spec
                end
              end

              def order_by_clause
                return unless keywords("ORDER", "BY")

                comma_separated { order_by_expression }
              end

              def limit_clause
                if keyword("LIMIT")
                  keyword("ALL") || expr
                  if (dialect.mysql? || dialect.sqlite?) && consume(:comma)
                    expr
                    return
                  end
                end
                return unless keyword("OFFSET")

                expr
                one_of("ROW", "ROWS")
              end

              def fetch_clause
                one_of("FIRST", "NEXT") || fail!("expected FIRST or NEXT")
                unless peek_keyword?("ROW") || peek_keyword?("ROWS")
                  expr
                  keyword("PERCENT")
                end
                one_of("ROW", "ROWS") || fail!("expected ROW or ROWS")
                return if keyword("ONLY")

                expect_keywords("WITH", "TIES")
              end

              def lock_clause
                one_of("UPDATE", "SHARE") || keywords("NO", "KEY", "UPDATE") || keywords("KEY", "SHARE") ||
                  fail!("expected UPDATE or SHARE")
                comma_separated { object_name } if keyword("OF")
                keyword("NOWAIT") || keywords("SKIP", "LOCKED")
              end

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
                    join_constraint(optional: true)
                  else
                    natural = keyword("NATURAL")
                    join = JOINS.find { |words| keywords(*words) }
                    unless join
                      fail!("expected a JOIN after NATURAL") if natural
                      break
                    end
                    table_factor
                    join_constraint(optional: natural)
                  end
                end
              end

              def join_constraint(optional:)
                if keyword("ON")
                  expr
                elsif keyword("USING")
                  parenthesized_identifiers
                elsif !optional
                  fail!("expected ON or USING")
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
