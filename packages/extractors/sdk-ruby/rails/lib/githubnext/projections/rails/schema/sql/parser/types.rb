# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          class Parser
            # Types, as sqlparser reads and writes them: `character varying(255)` is `CHARACTER VARYING(255)`, a type it
            # doesn't know is its name as written, with its modifiers.
            module Types
              # Types without arguments, and how each is written.
              PLAIN = {
                "BOOLEAN" => "BOOLEAN", "BOOL" => "BOOL", "FLOAT4" => "FLOAT4", "FLOAT32" => "Float32",
                "FLOAT64" => "FLOAT64", "FLOAT8" => "FLOAT8", "INT16" => "Int16", "INT32" => "Int32",
                "INT64" => "INT64", "INT128" => "Int128", "INT256" => "Int256", "HUGEINT" => "HUGEINT",
                "UBIGINT" => "UBIGINT", "UHUGEINT" => "UHUGEINT", "USMALLINT" => "USMALLINT", "UTINYINT" => "UTINYINT",
                "UINT8" => "UInt8", "UINT16" => "UInt16", "UINT32" => "UInt32", "UINT64" => "UInt64",
                "UINT128" => "UInt128", "UINT256" => "UInt256", "TINYBLOB" => "TINYBLOB", "MEDIUMBLOB" => "MEDIUMBLOB",
                "LONGBLOB" => "LONGBLOB", "UUID" => "UUID", "DATE" => "DATE", "DATE32" => "Date32", "JSON" => "JSON",
                "JSONB" => "JSONB", "REGCLASS" => "REGCLASS", "TINYTEXT" => "TINYTEXT", "MEDIUMTEXT" => "MEDIUMTEXT",
                "LONGTEXT" => "LONGTEXT", "BYTEA" => "BYTEA", "TRIGGER" => "TRIGGER"
              }.freeze

              # Integer types, which take a display width and, in MySQL, `UNSIGNED` or `SIGNED`.
              INTEGERS = %w[TINYINT INT2 SMALLINT MEDIUMINT INT INT4 INT8 INTEGER BIGINT].freeze

              # The integers whose `SIGNED` MySQL reads and leaves out.
              SIGNED = %w[TINYINT SMALLINT MEDIUMINT INT INTEGER BIGINT].freeze

              # Types with an optional length, and how each is written.
              LENGTHS = {
                "CLOB" => "CLOB", "BINARY" => "BINARY", "BLOB" => "BLOB", "BYTES" => "BYTES", "VARBIT" => "VARBIT",
                "DATETIME" => "DATETIME", "STRING" => "STRING", "TIMESTAMP_NTZ" => "TIMESTAMP_NTZ"
              }.freeze

              # Exact numbers, which take a precision and a scale.
              EXACT = {"NUMERIC" => "NUMERIC", "DECIMAL" => "DECIMAL", "DEC" => "DEC", "BIGNUMERIC" => "BIGNUMERIC",
                       "BIGDECIMAL" => "BIGDECIMAL"}.freeze

              # The types MySQL's `ZEROFILL` may follow.
              ZEROFILL = %w[TINYINT SMALLINT MEDIUMINT INT INTEGER BIGINT INT2 INT4 INT8 DECIMAL DEC NUMERIC FLOAT FLOAT4
                            FLOAT8 DOUBLE REAL].freeze

              def data_type
                type = sqlite_numeric_modifiers if dialect.sqlite?
                return type if type

                token = advance
                fail!("expected a data type name") unless token&.word?

                type = known_type(token) || custom_type
                if dialect.mysql? && ZEROFILL.include?(token.keyword) && keyword("ZEROFILL")
                  type = known("#{type.text} ZEROFILL")
                end
                if dialect.postgres?
                  while consume(:lbracket)
                    size = maybe { literal_uint }
                    expect(:rbracket)
                    type = Ast::DataType.new(text: "#{type.text}[#{size}]", kind: :array, name: nil, element: type)
                  end
                end
                if keyword("ARRAY")
                  size = nil
                  if consume(:lbracket)
                    size = maybe { literal_uint }
                    expect(:rbracket)
                  end
                  text = size.nil? ? "#{type.text} ARRAY" : "#{type.text} ARRAY[#{size}]"
                  type = Ast::DataType.new(text:, kind: :array, name: nil, element: type)
                end
                type
              end

              def optional_precision
                return nil unless consume(:lparen)

                number = literal_uint
                expect(:rparen)
                number
              end

              private

              def known(text, kind = :known) = Ast::DataType.new(text:, kind:, name: nil, element: nil)

              def length(number) = number.nil? ? "" : "(#{number})"

              def custom_type
                @index -= 1
                name = object_name
                modifiers = type_modifiers
                text = modifiers.nil? || modifiers.empty? ? name.to_s : "#{name}(#{modifiers.join(', ')})"
                Ast::DataType.new(text:, kind: :custom, name:, element: nil)
              end

              # The type its name names, or nil for a type sqlparser doesn't know.
              def known_type(token)
                name = token.keyword
                return nil if name.nil?
                return known(PLAIN.fetch(name)) if PLAIN.key?(name)
                return integer(name) if INTEGERS.include?(name)
                if LENGTHS.key?(name)
                  return known("#{LENGTHS.fetch(name)}#{length(optional_precision)}", name == "BINARY" ? :binary : :known)
                end
                return known("#{EXACT.fetch(name)}#{exact_number}#{unsigned_suffix(name)}") if EXACT.key?(name)

                other_type(name)
              end

              def unsigned_suffix(name)
                %w[DECIMAL DEC].include?(name) && keyword("UNSIGNED") ? " UNSIGNED" : ""
              end

              def other_type(name)
                case name
                when "FLOAT"
                  info = exact_number
                  known(keyword("UNSIGNED") ? "FLOAT#{info} UNSIGNED" : "FLOAT#{info}")
                when "REAL" then known(keyword("UNSIGNED") ? "REAL UNSIGNED" : "REAL")
                when "DOUBLE" then double
                when "VARCHAR", "NVARCHAR" then known("#{name}#{character_length}")
                when "CHARACTER", "CHAR" then character(name)
                when "VARBINARY" then known("VARBINARY#{binary_length}")
                when "BIT"
                  known(keyword("VARYING") ? "BIT VARYING#{length(optional_precision)}" : "BIT#{length(optional_precision)}")
                when "TIMESTAMP", "TIME" then time_type(name)
                when "TIMESTAMPTZ" then known("TIMESTAMPTZ#{length(optional_precision)}")
                when "TIMETZ" then known("TIMETZ#{length(optional_precision)}")
                when "INTERVAL" then interval_type
                when "FIXEDSTRING"
                  expect(:lparen)
                  size = literal_uint
                  expect(:rparen)
                  known("FixedString(#{size})")
                when "TEXT" then text_type
                when "ENUM", "ENUM8", "ENUM16" then known("#{name}(#{enum_values.join(', ')})")
                when "SET" then known("SET(#{string_values.join(', ')})")
                when "ARRAY"
                  expect(:lt)
                  inner = data_type
                  expect(:gt)
                  Ast::DataType.new(text: "ARRAY<#{inner.text}>", kind: :array, name: nil, element: inner)
                when "ANY"
                  return nil unless peek_keyword?("TYPE")

                  advance
                  known("ANY TYPE")
                when "TABLE" then table_type
                when "SIGNED", "UNSIGNED" then known(keyword("INTEGER") ? "#{name} INTEGER" : name)
                when "TSVECTOR", "TSQUERY" then dialect.postgres? ? known(name) : nil
                end
              end

              # `TEXT`, or, with modifiers, a type of its own: `TEXT(5)`.
              def text_type
                modifiers = type_modifiers
                return known("TEXT") if modifiers.nil?

                name = Ast::ObjectName.new(parts: [Ast::Ident.new(value: "TEXT", quote: nil, line: nil)])
                Ast::DataType.new(text: "TEXT(#{modifiers.join(', ')})", kind: :custom, name:, element: nil)
              end

              def integer(name)
                precision = optional_precision
                return known("#{name}#{length(precision)} UNSIGNED") if keyword("UNSIGNED")

                keyword("SIGNED") if dialect.mysql? && SIGNED.include?(name)
                known("#{name}#{length(precision)}")
              end

              def double
                if keyword("PRECISION")
                  return known(keyword("UNSIGNED") ? "DOUBLE PRECISION UNSIGNED" : "DOUBLE PRECISION")
                end

                info = exact_number
                known(keyword("UNSIGNED") ? "DOUBLE#{info} UNSIGNED" : "DOUBLE#{info}")
              end

              def character(name)
                if keyword("VARYING")
                  known("#{name} VARYING#{character_length}")
                elsif keywords("LARGE", "OBJECT")
                  known("#{name} LARGE OBJECT#{length(optional_precision)}")
                else
                  known("#{name}#{character_length}")
                end
              end

              def time_type(name)
                precision = length(optional_precision)
                zone = if keyword("WITH")
                         expect_keywords("TIME", "ZONE")
                         " WITH TIME ZONE"
                       elsif keyword("WITHOUT")
                         expect_keywords("TIME", "ZONE")
                         " WITHOUT TIME ZONE"
                       else
                         ""
                       end
                known("#{name}#{precision}#{zone}")
              end

              def interval_type
                return known("INTERVAL", :interval) unless dialect.postgres?

                fields = interval_fields
                precision = optional_precision
                text = +"INTERVAL"
                text << " #{fields}" if fields
                text << "(#{precision})" if precision
                known(text, :interval)
              end

              def interval_fields
                field = one_of("YEAR", "DAY", "HOUR", "MINUTE", "MONTH", "SECOND")
                return nil unless field
                return field unless %w[YEAR DAY HOUR MINUTE].include?(field) && keyword("TO")

                last = {"YEAR" => %w[MONTH], "DAY" => %w[HOUR MINUTE SECOND], "HOUR" => %w[MINUTE SECOND],
                        "MINUTE" => %w[SECOND]}.fetch(field)
                found = one_of(*last)
                fail!("expected #{last.join(', ')}") unless found
                "#{field} TO #{found}"
              end

              def table_type
                return known("TABLE") unless peek_is?(:lparen)

                fail!("table types aren't read")
              end

              def exact_number
                return "" unless consume(:lparen)

                precision = literal_uint
                scale = consume(:comma) ? signed_integer : nil
                expect(:rparen)
                scale.nil? ? "(#{precision})" : "(#{precision},#{scale})"
              end

              def character_length
                return "" unless consume(:lparen)

                text = if keyword("MAX") then "MAX"
                       else
                         size = literal_uint.to_s
                         unit = one_of("CHARACTERS", "OCTETS")
                         unit ? "#{size} #{unit}" : size
                       end
                expect(:rparen)
                "(#{text})"
              end

              def binary_length
                return "" unless consume(:lparen)

                text = keyword("MAX") ? "MAX" : literal_uint.to_s
                expect(:rparen)
                "(#{text})"
              end

              # A type's modifiers, as written back: `(Point, 4326)`; nil without parentheses.
              def type_modifiers
                return nil unless consume(:lparen)

                modifiers = []
                loop do
                  token = advance
                  case token&.type
                  when :word then modifiers << ident(token).to_s
                  when :number then modifiers << (token.extra ? "#{token.value}L" : token.value)
                  when :string then modifiers << "'#{Ast.escape_quoted(token.value, "'")}'"
                  when :comma then next
                  when :rparen then break
                  else fail!("expected type modifiers")
                  end
                end
                modifiers
              end

              def enum_values
                expect(:lparen)
                values = comma_separated do
                  name = "'#{Ast.escape_quoted(literal_string, "'")}'"
                  consume(:eq) ? "#{name} = #{signed_number}" : name
                end
                expect(:rparen)
                values
              end

              def signed_number
                sign = if consume(:minus) then "-"
                       elsif consume(:plus) then "+"
                       else ""
                       end
                token = advance
                fail!("expected a number") unless token&.type == :number
                sign == "-" ? "-#{token.value}" : token.value
              end

              def string_values
                expect(:lparen)
                values = []
                loop do
                  token = advance
                  fail!("expected a string") unless token&.type == :string
                  values << "'#{Ast.escape_quoted(token.value, "'")}'"
                  token = advance
                  break if token&.type == :rparen
                  fail!("expected , or )") unless token&.type == :comma
                end
                values
              end

              # SQLite's type with signed or decimal modifiers, `DECIMAL(-1)`, `REAL(10.5)`, which it reads as a type of
              # its own; nil for any other.
              def sqlite_numeric_modifiers
                first = peek
                return nil unless first&.word? && peek_is?(:lparen, 1)

                modifiers = []
                at = 2
                nonstandard = false
                closed = false
                2.times do
                  sign = %i[minus plus].include?(peek(at)&.type) ? peek(at).value : ""
                  unless sign.empty?
                    nonstandard = true
                    at += 1
                  end
                  number = peek(at)
                  return nil unless number&.type == :number

                  nonstandard ||= !number.value.match?(/\A[0-9]+\z/) || number.value.to_i >= 2**64
                  modifiers << "#{sign}#{number.value}"
                  case peek(at + 1)&.type
                  when :rparen
                    closed = true
                    break
                  when :comma then at += 2
                  else return nil
                  end
                end
                return nil unless closed && nonstandard

                @index += at + 2
                name = Ast::ObjectName.new(parts: [ident(first)])
                Ast::DataType.new(text: "#{name}(#{modifiers.join(', ')})", kind: :custom, name:, element: nil)
              end
            end
          end
        end
      end
    end
  end
end
