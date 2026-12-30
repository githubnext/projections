# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # Column definitions: their types, options, generated values and sequences.
            module Definitions
              private

              # SQLite's columns may leave out their type, which a keyword of an option or the list's end follows.
              SQLITE_TYPELESS = %w[CONSTRAINT PRIMARY NOT UNIQUE CHECK DEFAULT COLLATE REFERENCES GENERATED AS].freeze

              def column_definition
                name = identifier
                type = if dialect.sqlite? && (!peek&.word? || SQLITE_TYPELESS.include?(peek.keyword))
                         Ast::DataType.new(text: "", kind: :known, name: nil, element: nil)
                       else
                         data_type
                       end
                Ast::ColumnDef.new(name:, data_type: type, options: column_options)
              end

              def column_options
                options = []
                loop do
                  if keyword("CONSTRAINT")
                    name = identifier
                    option = column_option
                    fail!("constraint details after CONSTRAINT <name>") unless option
                    options << option.with(name:)
                  elsif (option = column_option)
                    options << option
                  else
                    break
                  end
                end
                options
              end

              def option(kind, value = nil) = Ast::ColumnOption.new(name: nil, kind:, value:)

              # One option of a column, or nil.
              def column_option
                with_column_definition(true) { column_option_inner }
              end

              def column_option_inner
                if keywords("CHARACTER", "SET") then option(:character_set, object_name)
                elsif keyword("COLLATE") then option(:collation, object_name)
                elsif keywords("NOT", "NULL") then option(:not_null)
                elsif keyword("COMMENT") then option(:comment, comment_value)
                elsif keyword("NULL") then option(:null)
                elsif keyword("DEFAULT") then option(:default, expr)
                elsif keyword("UNIQUE")
                  keyword("KEY") if dialect.mysql?
                  nulls_distinct
                  option(:unique, constraint_characteristics)
                elsif keywords("PRIMARY", "KEY") || (dialect.mysql? && keyword("KEY"))
                  option(:primary_key, constraint_characteristics)
                elsif keyword("REFERENCES") then option(:foreign_key, references(nil, []))
                elsif keyword("CHECK")
                  expect(:lparen)
                  check = with_column_definition(false) { expr }
                  expect(:rparen)
                  keywords("NO", "INHERIT")
                  keyword("ENFORCED") || keywords("NOT", "ENFORCED")
                  option(:check, check)
                else
                  column_option_dialect
                end
              end

              # As sqlparser does, a keyword another dialect reads here is read and passed over: PostgreSQL's
              # `AUTO_INCREMENT` is read as nothing, and the next option, if any, after it.
              def column_option_dialect
                if keyword("AUTO_INCREMENT") && dialect.mysql? then option(:auto_increment)
                elsif keyword("AUTOINCREMENT") && dialect.sqlite? then option(:auto_increment)
                elsif keyword("ASC") && dialect.sqlite? then option(:other)
                elsif keyword("DESC") && dialect.sqlite? then option(:other)
                elsif keywords("ON", "UPDATE") && dialect.mysql? then option(:on_update, expr)
                elsif keyword("GENERATED") then generated
                elsif dialect.postgres? && peek_keyword?("OPTIONS") then generic_options
                elsif keyword("AS") && !dialect.postgres? then generated_as
                elsif keyword("SRID") && dialect.mysql? then option(:other, expr)
                elsif keyword("IDENTITY") && sql_server? then nil
                elsif dialect.sqlite? && keywords("ON", "CONFLICT")
                  one_of("ROLLBACK", "ABORT", "FAIL", "IGNORE", "REPLACE") || fail!
                  option(:other)
                elsif keyword("INVISIBLE") then option(:other)
                end
              end

              # Whether the dialect is SQL Server, whose `IDENTITY` the other dialects read and pass over: never, for a
              # dump's.
              def sql_server? = false

              # PostgreSQL's `OPTIONS (key 'value', ...)` of a foreign table's column.
              def generic_options
                advance
                expect(:lparen)
                comma_separated0(:rparen) do
                  identifier
                  value
                end
                expect(:rparen)
                option(:other)
              end

              def generated
                if keywords("ALWAYS", "AS", "IDENTITY") || keywords("BY", "DEFAULT", "AS", "IDENTITY")
                  if consume(:lparen)
                    sequence_options
                    expect(:rparen)
                  end
                  return option(:identity)
                end
                return nil unless keywords("ALWAYS", "AS")
                return nil unless consume(:lparen)

                expression = with_column_definition(false) { expr }
                expect(:rparen)
                stored = keyword("STORED")
                fail!("expected STORED") if !stored && dialect.postgres?
                keyword("VIRTUAL") unless stored
                option(:generated, [expression, stored])
              end

              def generated_as
                expect(:lparen)
                expression = expr
                expect(:rparen)
                stored = keyword("STORED")
                keyword("VIRTUAL") unless stored
                option(:generated, [expression, stored])
              end

              SEQUENCE_OPTIONS = {
                "INCREMENT" => :increment, "MINVALUE" => :minvalue, "MAXVALUE" => :maxvalue, "START" => :start,
                "CACHE" => :cache, "CYCLE" => :cycle
              }.freeze

              def sequence_options
                seen = []
                loop do
                  kind = sequence_option
                  break unless kind
                  fail!("specified more than once") if seen.include?(kind)

                  seen << kind
                end
              end

              def sequence_option
                if keyword("INCREMENT")
                  keyword("BY")
                  sequence_number
                  :increment
                elsif keyword("MINVALUE") then sequence_number && :minvalue
                elsif keywords("NO", "MINVALUE") then :minvalue
                elsif keyword("MAXVALUE") then sequence_number && :maxvalue
                elsif keywords("NO", "MAXVALUE") then :maxvalue
                elsif keyword("START")
                  keyword("WITH")
                  sequence_number
                  :start
                elsif keyword("CACHE") then sequence_number && :cache
                elsif keywords("NO", "CYCLE") || keyword("CYCLE") then :cycle
                end
              end

              def sequence_number
                consume(:minus) || consume(:plus)
                token = advance
                fail!("expected a number") unless token&.type == :number
                true
              end

              def nulls_distinct
                return nil unless keyword("NULLS")

                negated = keyword("NOT")
                expect_keyword("DISTINCT")
                negated ? :not_distinct : :distinct
              end
            end
          end
        end
      end
    end
  end
end
