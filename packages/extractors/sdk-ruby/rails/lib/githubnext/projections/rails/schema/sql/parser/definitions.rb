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
