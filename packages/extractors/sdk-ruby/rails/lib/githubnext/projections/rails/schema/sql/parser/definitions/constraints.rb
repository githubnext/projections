# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # Table constraints and references, and ALTER TABLE operations.
            module Definitions
              private

              def constraint_characteristics
                deferrable = nil
                initially = nil
                enforced = nil
                loop do
                  if deferrable.nil? && keywords("NOT", "DEFERRABLE") then deferrable = false
                  elsif deferrable.nil? && keyword("DEFERRABLE") then deferrable = true
                  elsif initially.nil? && keyword("INITIALLY")
                    initially = if keyword("DEFERRED") then :deferred
                                elsif keyword("IMMEDIATE") then :immediate
                                else fail!("expected one of DEFERRED or IMMEDIATE")
                                end
                  elsif enforced.nil? && keyword("ENFORCED") then enforced = true
                  elsif enforced.nil? && keywords("NOT", "ENFORCED") then enforced = false
                  else break
                  end
                end
                return nil if deferrable.nil? && initially.nil? && enforced.nil?

                Ast::Characteristics.new(deferrable:, initially:)
              end

              # `REFERENCES <table> [(<columns>)]` and its actions, after `REFERENCES`.
              def references(name, columns)
                foreign_table = object_name
                referred_columns = parenthesized_identifiers(optional: true)
                on_delete = nil
                on_update = nil
                matched = false
                loop do
                  if !matched && keyword("MATCH")
                    one_of("FULL", "PARTIAL", "SIMPLE") || fail!("expected one of FULL, PARTIAL or SIMPLE")
                    matched = true
                  elsif on_delete.nil? && keywords("ON", "DELETE") then on_delete = referential_action
                  elsif on_update.nil? && keywords("ON", "UPDATE") then on_update = referential_action
                  else break
                  end
                end
                Ast::Constraint.new(kind: :foreign_key, name:, columns:, foreign_table:, referred_columns:, on_delete:,
                                    on_update:, characteristics: constraint_characteristics)
              end

              def referential_action
                if keyword("RESTRICT") then "restrict"
                elsif keyword("CASCADE") then "cascade"
                elsif keywords("SET", "NULL") then "set null"
                elsif keywords("NO", "ACTION") then "no action"
                elsif keywords("SET", "DEFAULT") then "set default"
                else fail!("expected one of RESTRICT, CASCADE, SET NULL, NO ACTION or SET DEFAULT")
                end
              end

              def optional_index_name
                peek_keyword?("USING") ? nil : optional_identifier
              end

              # A table constraint, or nil when the list's next item is a column.
              def table_constraint
                start = @index
                name = nil
                if keyword("CONSTRAINT")
                  name = if dialect.mysql? && %w[CHECK PRIMARY UNIQUE FOREIGN].include?(peek&.keyword) then nil
                         else identifier
                         end
                end
                token = advance
                case token&.keyword
                when "UNIQUE" then unique_constraint(name)
                when "PRIMARY" then primary_key_constraint(name)
                when "FOREIGN" then foreign_key_constraint(name)
                when "CHECK" then check_constraint(name)
                when "INDEX", "KEY"
                  return index_constraint if dialect.mysql? && name.nil?

                  not_a_constraint(name, start)
                when "FULLTEXT", "SPATIAL"
                  return not_a_constraint(name, start) unless dialect.mysql?
                  fail!("FULLTEXT or SPATIAL option without constraint name") if name

                  one_of("KEY", "INDEX")
                  index_name = optional_identifier
                  Ast::Constraint.new(kind: token.keyword == "FULLTEXT" ? :fulltext : :spatial, name: index_name,
                                      columns: index_columns)
                when "EXCLUDE"
                  if dialect.postgres? && (name || peek_keyword?("USING") || peek_is?(:lparen))
                    return exclude_constraint(name)
                  end

                  not_a_constraint(name, start)
                else not_a_constraint(name, start)
                end
              end

              def not_a_constraint(name, start)
                fail!("expected PRIMARY, UNIQUE, FOREIGN, CHECK, or EXCLUDE") if name

                @index = start
                nil
              end

              def unique_constraint(name)
                fail!("not read") if keywords("USING", "INDEX")
                display = one_of("KEY", "INDEX")
                fail!("expected index name or column list") if display && !dialect.mysql?
                not_distinct = nulls_distinct == :not_distinct
                index_name = optional_index_name
                using = optional_index_type
                columns = index_columns
                include_columns
                index_options
                Ast::Constraint.new(kind: :unique, name:, index_name:, columns:, using:,
                                    nulls_not_distinct: not_distinct, characteristics: constraint_characteristics)
              end

              def primary_key_constraint(name)
                expect_keyword("KEY")
                fail!("not read") if keywords("USING", "INDEX")
                index_name = optional_index_name
                using = optional_index_type
                columns = index_columns
                include_columns
                index_options
                Ast::Constraint.new(kind: :primary_key, name:, index_name:, columns:, using:,
                                    characteristics: constraint_characteristics)
              end

              def include_columns
                return [] unless keyword("INCLUDE")

                expect(:lparen)
                columns = comma_separated { identifier }
                expect(:rparen)
                columns
              end

              def foreign_key_constraint(name)
                expect_keyword("KEY")
                optional_identifier
                columns = parenthesized_identifiers
                expect_keyword("REFERENCES")
                references(name, columns)
              end

              def check_constraint(name)
                expect(:lparen)
                check = expr
                expect(:rparen)
                keywords("NO", "INHERIT")
                keyword("ENFORCED") || keywords("NOT", "ENFORCED")
                Ast::Constraint.new(kind: :check, name:, expr: check)
              end

              def index_constraint
                name = optional_index_name
                using = optional_index_type
                columns = index_columns
                index_options
                Ast::Constraint.new(kind: :index, name:, columns:, using:)
              end

              def exclude_constraint(name)
                method = keyword("USING") ? identifier : nil
                expect(:lparen)
                elements = comma_separated { exclude_element }
                expect(:rparen)
                include_columns
                where = nil
                if keyword("WHERE")
                  expect(:lparen)
                  where = expr
                  expect(:rparen)
                end
                Ast::Constraint.new(kind: :exclude, name:, using: method, elements:, where:,
                                    characteristics: constraint_characteristics)
              end

              def exclude_element
                column = index_column
                expect_keyword("WITH")
                operator = if keyword("OPERATOR") then "OPERATOR(#{operator_parts.join('.')})"
                           else
                             token = advance
                             fail! if token.nil?
                             token.word? ? ident(token).to_s : token.value.to_s
                           end
                "#{column} WITH #{operator}"
              end

              def alter_operation
                if keyword("ADD")
                  constraint = table_constraint
                  fail!("not read") unless constraint

                  not_valid = keywords("NOT", "VALID")
                  return Ast::AlterOperation.new(kind: :add_constraint, column: nil, constraint:, not_valid:,
                                                 value: nil)
                end
                fail!("not read") unless keyword("ALTER")

                keyword("COLUMN")
                column = identifier
                if keywords("SET", "DEFAULT")
                  return Ast::AlterOperation.new(kind: :set_default, column:, constraint: nil, not_valid: false,
                                                 value: expr)
                end
                fail!("not read") unless keywords("ADD", "GENERATED")

                keyword("ALWAYS") || keywords("BY", "DEFAULT")
                expect_keywords("AS", "IDENTITY")
                if peek_is?(:lparen)
                  expect(:lparen)
                  sequence_options
                  expect(:rparen)
                end
                Ast::AlterOperation.new(kind: :add_generated, column:, constraint: nil, not_valid: false, value: nil)
              end
            end
          end
        end
      end
    end
  end
end
