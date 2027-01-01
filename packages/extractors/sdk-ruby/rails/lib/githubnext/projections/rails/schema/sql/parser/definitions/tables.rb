# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # CREATE TABLE: its name, its elements and the clauses each dialect writes after them.
            module Definitions
              private

              def create_table(temporary, unlogged)
                if_not_exists = keywords("IF", "NOT", "EXISTS")
                name = object_name
                partition_of = keywords("PARTITION", "OF")
                object_name if partition_of
                identifier if keywords("ON", "CLUSTER")
                like = table_like
                clone = keyword("CLONE") ? maybe { object_name } || true : nil
                columns, constraints = table_elements(partition_of)
                partition_bounds if partition_of
                sqlite_options = sqlite_table_options
                hive_formats
                options = table_configuration
                if keywords("ORDER", "BY")
                  if consume(:lparen)
                    comma_separated { expr } unless peek_is?(:rparen)
                    expect(:rparen)
                  else
                    expr
                  end
                end
                on_commit if keywords("ON", "COMMIT")
                query = if keyword("AS") then self.query
                        elsif dialect.mysql? && peek_keyword?("SELECT") then self.query
                        end
                (keywords("WITH", "DATA") || keywords("WITH", "NO", "DATA")) if query
                Ast::CreateTable.new(name:, if_not_exists:, temporary:, unlogged:, columns:, constraints:,
                                     query: !query.nil?, like: !like.nil?, clone: !clone.nil?, options:, comment: nil,
                                     sqlite_options:)
              end

              def table_like
                if dialect.postgres? && consume(:lparen)
                  unless keyword("LIKE")
                    @index -= 1
                    return nil
                  end
                  object_name
                  keywords("INCLUDING", "DEFAULTS") || keywords("EXCLUDING", "DEFAULTS")
                  expect(:rparen)
                  return true
                end
                return nil unless keyword("LIKE") || keyword("ILIKE")

                object_name
                true
              end

              def partition_bounds
                return if keyword("DEFAULT")

                expect_keywords("FOR", "VALUES")
                if keyword("IN")
                  bound_list { expr }
                elsif keyword("FROM")
                  bound_list { partition_bound }
                  expect_keyword("TO")
                  bound_list { partition_bound }
                elsif keyword("WITH")
                  expect(:lparen)
                  expect_keyword("MODULUS")
                  literal_uint
                  expect(:comma)
                  expect_keyword("REMAINDER")
                  literal_uint
                  expect(:rparen)
                else
                  fail!("expected IN, FROM, or WITH after FOR VALUES")
                end
              end

              def bound_list(&)
                expect(:lparen)
                fail!("expected at least one value") if peek_is?(:rparen)
                comma_separated(&)
                expect(:rparen)
              end

              def partition_bound
                keyword("MINVALUE") || keyword("MAXVALUE") || expr
              end

              def on_commit
                keywords("DELETE", "ROWS") || keywords("PRESERVE", "ROWS") || keyword("DROP") ||
                  fail!("Expecting DELETE ROWS, PRESERVE ROWS or DROP")
              end

              # SQLite's `WITHOUT ROWID` and `STRICT`, after the list.
              def sqlite_table_options
                leading_comma = consume(:comma)
                first = sqlite_table_option
                unless first
                  @index -= 1 if leading_comma
                  return []
                end
                found = [first]
                while consume(:comma)
                  option = sqlite_table_option
                  fail!("expected WITHOUT ROWID or STRICT") unless option
                  found << option
                end
                found
              end

              def sqlite_table_option
                if keyword("WITHOUT")
                  expect_keyword("ROWID")
                  :without_rowid
                elsif keyword("STRICT")
                  :strict
                end
              end

              # Hive's table formats, which any dialect reads: `ROW FORMAT`, `STORED AS`, `LOCATION`.
              def hive_formats
                loop do
                  if keyword("STORED")
                    fail!("hive formats aren't read")
                  elsif keyword("LOCATION")
                    literal_string
                  elsif keyword("ROW")
                    fail!("hive formats aren't read")
                  else
                    break
                  end
                end
              end

              # The table's options after its list: PostgreSQL's `INHERITS`, `WITH (...)` and `PARTITION BY`, and
              # MySQL's `ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 ...`, which are what's read of them.
              def table_configuration
                if keyword("INHERITS")
                  expect(:lparen)
                  comma_separated { object_name }
                  expect(:rparen)
                end
                with = options("WITH")
                properties = options("TBLPROPERTIES")
                expr if dialect.postgres? && keywords("PARTITION", "BY")
                return [] unless with.empty? && properties.empty?

                plain_options
              end

              def plain_options
                found = []
                while (option = plain_option)
                  found << option
                  consume(:comma)
                end
                found
              end

              def plain_option
                if keywords("START", "TRANSACTION")
                  return Ast::TableOption.new(kind: :other, key: nil, value: "START TRANSACTION")
                end
                if keyword("COMMENT")
                  consume(:eq)
                  token = advance
                  fail!("expected Token::SingleQuotedString") unless token&.type == :string
                  return Ast::TableOption.new(kind: :comment, key: nil, value: token.value)
                end
                return engine if keyword("ENGINE")
                return tablespace if keyword("TABLESPACE")
                return union_option if keyword("UNION")

                key = OPTION_KEYS.find { |words| keywords(*words) }
                return nil unless key

                consume(:eq)
                value = maybe { self.value }
                value = Ast::Identifier.new(ident: identifier) if value.nil?
                Ast::TableOption.new(kind: :key_value, key: key.join(" "), value:)
              end

              def engine
                consume(:eq)
                token = advance
                fail!("expected Token::Word") unless token&.word?
                if peek_is?(:lparen)
                  expect(:lparen)
                  values = comma_separated0(:rparen) { identifier }
                  expect(:rparen)
                  return Ast::TableOption.new(kind: :other, key: "ENGINE", value: "ENGINE = #{token.value}(#{Ast.comma(values)})")
                end
                Ast::TableOption.new(kind: :named, key: "ENGINE", value: token.value)
              end

              def tablespace
                consume(:eq)
                token = advance
                fail!("expected Token::Word") unless token&.word? || token&.type == :string
                text = "TABLESPACE #{token.value}"
                if keyword("STORAGE")
                  consume(:eq)
                  storage = advance
                  fail!("expected Token::Word") unless storage&.word?
                  kind = storage.value.upcase
                  fail!("Storage type (DISK or MEMORY)") unless %w[DISK MEMORY].include?(kind)

                  text << " STORAGE #{kind}"
                end
                Ast::TableOption.new(kind: :other, key: "TABLESPACE", value: text)
              end

              def union_option
                consume(:eq)
                expect(:lparen)
                tables = comma_separated0(:rparen) { identifier }
                expect(:rparen)
                Ast::TableOption.new(kind: :other, key: "UNION", value: "UNION = (#{Ast.comma(tables)})")
              end

              # A table's columns and constraints, in its parenthesized list.
              def table_elements(partition_of)
                columns = []
                constraints = []
                return [columns, constraints] if !consume(:lparen) || consume(:rparen)

                loop do
                  constraint = table_constraint
                  if constraint
                    constraints << constraint
                  elsif peek&.word? || (peek_is?(:string) && dialect.sqlite?)
                    columns << (partition_of ? partition_column : column_definition)
                  else
                    fail!("column name or constraint definition")
                  end
                  comma = consume(:comma)
                  rparen = peek_is?(:rparen)
                  fail!("',' or ')' after column definition") if !comma && !rparen
                  if rparen && !comma
                    advance
                    break
                  end
                end
                [columns, constraints]
              end

              def partition_column
                name = identifier
                keywords("WITH", "OPTIONS")
                Ast::ColumnDef.new(name:, data_type: Ast::DataType.new(text: "", kind: :known, name: nil, element: nil),
                                   options: column_options)
              end
            end
          end
        end
      end
    end
  end
end
