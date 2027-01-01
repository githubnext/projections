# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # The statements a dump writes that reading it applies, and the parts they're made of.
            module Definitions
              # The keywords of `CREATE` that name an object reading a dump doesn't apply.
              VIEW_STARTS = [%w[MATERIALIZED], %w[VIEW], %w[SECURE MATERIALIZED VIEW], %w[SECURE VIEW]].freeze

              # MySQL's table options of a key and a value, by the words that name each.
              OPTION_KEYS = [
                %w[DEFAULT CHARSET], %w[CHARSET], %w[DEFAULT CHARACTER SET], %w[CHARACTER SET], %w[DEFAULT COLLATE],
                %w[COLLATE], %w[DATA DIRECTORY], %w[INDEX DIRECTORY], %w[KEY_BLOCK_SIZE], %w[ROW_FORMAT], %w[PACK_KEYS],
                %w[STATS_AUTO_RECALC], %w[STATS_PERSISTENT], %w[STATS_SAMPLE_PAGES], %w[DELAY_KEY_WRITE],
                %w[COMPRESSION], %w[ENCRYPTION], %w[MAX_ROWS], %w[MIN_ROWS], %w[AUTOEXTEND_SIZE], %w[AVG_ROW_LENGTH],
                %w[CHECKSUM], %w[CONNECTION], %w[ENGINE_ATTRIBUTE], %w[PASSWORD], %w[SECONDARY_ENGINE_ATTRIBUTE],
                %w[INSERT_METHOD], %w[AUTO_INCREMENT]
              ].freeze

              # The index types `USING` names, and how each is written.
              INDEX_TYPES = {"BTREE" => "BTREE", "HASH" => "HASH", "GIN" => "GIN", "GIST" => "GIST",
                             "SPGIST" => "SPGIST", "BRIN" => "BRIN", "BLOOM" => "BLOOM"}.freeze

              # The objects `COMMENT ON` names.
              COMMENT_OBJECTS = %w[COLLATION COLUMN DATABASE DOMAIN EXTENSION FUNCTION INDEX PROCEDURE ROLE SCHEMA
                                   SEQUENCE TABLE TYPE USER VIEW].freeze

              def create
                or_replace = keywords("OR", "REPLACE")
                keywords("OR", "ALTER")
                one_of("SET", "MULTISET")
                keyword("LOCAL")
                keyword("GLOBAL")
                keyword("TRANSIENT")
                temporary = !one_of("TEMP", "TEMPORARY").nil?
                keyword("VOLATILE")
                unlogged = peek_keywords?("UNLOGGED", "TABLE")
                advance if unlogged
                view_parameters
                fail!("not read") if peek_keywords?("SNAPSHOT", "TABLE") || peek_keywords?("TEXT", "SEARCH")
                return create_table(temporary, unlogged) if keyword("TABLE")
                return create_view(or_replace) if VIEW_STARTS.any? { |words| peek_keywords?(*words) }

                fail!("not read") if or_replace
                return create_extension if keyword("EXTENSION")
                return create_index(false) if keyword("INDEX")
                return create_index(true) if keywords("UNIQUE", "INDEX")
                return create_type if keyword("TYPE")

                fail!("not read")
              end

              def alter
                kind = peek&.keyword
                if kind == "TABLE"
                  advance
                elsif %w[ICEBERG FOREIGN].include?(kind)
                  advance
                  expect_keyword("TABLE")
                else
                  fail!("not read")
                end
                keywords("IF", "EXISTS")
                keyword("ONLY")
                name = object_name
                identifier if keywords("ON", "CLUSTER")
                operations = comma_separated { alter_operation }
                Ast::AlterTable.new(name:, operations:)
              end

              def comment
                keywords("IF", "EXISTS")
                expect_keyword("ON")
                object_type = comment_object
                object_name = self.object_name
                expect_keyword("IS")
                comment = keyword("NULL") ? nil : literal_string
                Ast::Comment.new(object_type:, object_name:, comment:)
              end

              def comment_object
                kind = advance&.keyword
                case kind
                when *COMMENT_OBJECTS then kind
                when "FOREIGN"
                  expect_keyword("TABLE")
                  "FOREIGN TABLE"
                when "MATERIALIZED"
                  expect_keyword("VIEW")
                  "MATERIALIZED VIEW"
                else fail!("expected comment object_type")
                end
              end

              def insert
                if dialect.mysql?
                  one_of("LOW_PRIORITY", "DELAYED", "HIGH_PRIORITY")
                  keyword("IGNORE")
                elsif dialect.sqlite? && keyword("OR")
                  one_of("ROLLBACK", "ABORT", "FAIL", "IGNORE", "REPLACE") || fail!
                end
                keyword("OVERWRITE")
                keyword("INTO")
                keyword("LOCAL")
                fail!("not read") if peek_keyword?("DIRECTORY")
                keyword("TABLE")
                table = object_name
                if dialect.postgres? && !subquery_start? && !%w[DEFAULT VALUES].include?(peek&.keyword) &&
                   !peek_keywords?("OVERRIDING", "SYSTEM") && !peek_keywords?("OVERRIDING", "USER")
                  keyword("AS") ? identifier : optional_identifier
                end
                rows = nil
                unless keywords("DEFAULT", "VALUES")
                  parenthesized_identifiers(optional: true, allow_empty: dialect.mysql?) unless subquery_start?
                  if keyword("OVERRIDING")
                    one_of("SYSTEM", "USER") || fail!
                    expect_keyword("VALUE")
                  end
                  if dialect.mysql? && keyword("SET")
                    comma_separated { assignment }
                  else
                    rows = insert_source
                  end
                end
                insert_tail
                Ast::Insert.new(table:, rows:)
              end

              private

              # The rows of `VALUES`, or nil for another query.
              def insert_source
                if keyword("VALUES")
                  rows = values_rows
                  order_by_clause
                  limit_clause
                  return rows
                end
                query
                nil
              end

              def insert_tail
                if dialect.mysql? && keyword("AS")
                  object_name
                  parenthesized_identifiers(optional: true)
                end
                if keyword("ON")
                  if keyword("CONFLICT")
                    if keywords("ON", "CONSTRAINT")
                      object_name
                    elsif peek_is?(:lparen)
                      parenthesized_identifiers
                      expr if keyword("WHERE")
                    end
                    expect_keyword("DO")
                    unless keyword("NOTHING")
                      expect_keywords("UPDATE", "SET")
                      comma_separated { assignment }
                      expr if keyword("WHERE")
                    end
                  else
                    expect_keywords("DUPLICATE", "KEY", "UPDATE")
                    comma_separated { assignment }
                  end
                end
                comma_separated { select_items_one } if keyword("RETURNING")
              end

              def select_items_one
                item = wildcard_expression
                select_alias unless item.is_a?(Ast::Wildcard)
              end

              def assignment
                object_name
                expect(:eq)
                expr
              end

              # MySQL's `ALGORITHM=`, `DEFINER=` and `SQL SECURITY` before `VIEW`.
              def view_parameters
                if keyword("ALGORITHM")
                  expect(:eq)
                  one_of("UNDEFINED", "MERGE", "TEMPTABLE") || fail!
                end
                if keyword("DEFINER")
                  expect(:eq)
                  grantee
                end
                return unless keywords("SQL", "SECURITY")

                one_of("DEFINER", "INVOKER") || fail!
              end

              def grantee
                name = object_name
                return unless dialect.mysql? && name.parts.length == 1 && consume(:at_sign)

                identifier
              end
            end
          end
        end
      end
    end
  end
end

require_relative "definitions/views"
require_relative "definitions/tables"
require_relative "definitions/columns"
require_relative "definitions/constraints"
