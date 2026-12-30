# frozen_string_literal: true

require "json"

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # Literals as SQL writes them: defaults, numbers and PostgreSQL's array literals.
          module Values
            module_function

            # A number as JSON: an integer, a finite float, or its text.
            def number(text)
              integer = integer(text)
              return integer if integer

              float = float(text)
              float.nil? ? text : float
            end

            # The 64-bit integer `text` writes, or nil.
            def integer(text)
              return nil unless text.match?(/\A[+-]?[0-9]+\z/)

              value = text.to_i
              value.bit_length < 64 ? value : nil
            end

            # The finite float `text` writes, or nil.
            def float(text)
              return nil unless text.match?(/\A[+-]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][+-]?[0-9]+)?\z/)

              value = text.to_f
              value.finite? ? value : nil
            end

            def null?(expr) = expr.is_a?(Ast::Literal) && expr.value.kind == :null

            # Whether `expr` is a sequence's next value, which fills a column rather than being its default:
            # PostgreSQL's `nextval(...)`.
            def sequence?(expr)
              case expr
              when Ast::Function then expr.name.to_s.casecmp?("nextval")
              when Ast::CompoundIdentifier then expr.idents.last.value.casecmp?("nextval")
              else expr.to_s.upcase(:ascii).start_with?("NEXT VALUE FOR ")
              end
            end

            # A literal, alone or cast once as pg_dump writes it (`'USD'::character varying`): its text and whether it
            # was quoted; nil for any other expression.
            def literal(expr)
              case expr
              when Ast::Cast
                expr.kind == :double_colon && expr.expr.is_a?(Ast::Literal) ? literal(expr.expr) : nil
              when Ast::Literal
                value = expr.value
                if value.kind == :number then [value.value, false]
                elsif value.text? then [value.value, true]
                end
              when Ast::UnaryOp
                return nil unless expr.op == "-"

                text, quoted = literal(expr.expr)
                text.nil? || quoted ? nil : ["-#{text}", false]
              end
            end

            # A PostgreSQL array literal's elements: `{a,"b c",NULL}`, with nil for an unquoted `NULL`.
            def array(literal)
              inner = literal.gsub(/\A\p{White_Space}+|\p{White_Space}+\z/, "")
              return nil unless inner.start_with?("{") && inner.end_with?("}") && inner.length >= 2

              inner = inner[1...-1]
              return [] if inner.empty?

              items = []
              item = +""
              quoted = false
              escaped = false
              written = false
              element = ->(text, literal) { literal || !text.casecmp?("NULL") ? text : nil }
              inner.each_char do |char|
                if escaped
                  item << char
                  escaped = false
                elsif char == "\\"
                  escaped = true
                  written = true
                elsif char == '"'
                  quoted = !quoted
                  written = true
                elsif char == "," && !quoted
                  items << element.call(item, written)
                  item = +""
                  written = false
                else
                  item << char
                end
              end
              items << element.call(item, written)
            end
          end

          # SQL column types and defaults as the Rails types and values `bin/rails db:schema:dump` writes for them.
          module RailsTypes
            # MySQL's default length of a string, which the dumper leaves out.
            MYSQL_DEFAULT_LIMIT = 255
            # The limits Rails writes for sized integers and floats.
            SMALLINT_LIMIT = 2
            MEDIUMINT_LIMIT = 3
            TINYINT_LIMIT = 1
            DOUBLE_LIMIT = 53
            REAL_LIMIT = 24
            # The deepest a JSON default nests and is read as JSON: serde_json's default recursion limit, 128, refuses
            # the 128th level, so the Rust reader kept a deeper default as its literal.
            JSON_NESTING = 127

            # The types schema.rb writes by their own name.
            NAMED = %w[
              json jsonb uuid citext inet cidr macaddr macaddr8 hstore xml tsvector tsquery point line lseg box path
              polygon circle money ltree oid int4range int8range numrange tsrange tstzrange daterange year
            ].freeze

            module_function

            # A column's Rails type and the options that size it (`limit`, `precision`, `scale`, `array`, `unsigned`,
            # `size`, `enum_type`).
            def rails_type(data_type, dialect, enums)
              written = data_type.to_s
              options = {}
              while written.end_with?("[]")
                written = written.delete_suffix("[]")
                options["array"] = true
              end
              name = Ddl.unqualified(trim(written))
              custom = data_type.custom
              if custom && enums.include?(Ddl.object(custom))
                options["enum_type"] = Ddl.object(custom)
                return ["enum", options]
              end
              open = name.index("(")
              close = name.rindex(")")
              words, args = if open && close && open < close
                              ["#{name[...open]} #{name[(close + 1)..]}", arguments(name[(open + 1)...close])]
                            else
                              [name, []]
                            end
              words = words.split(/[[:space:]]+/).reject(&:empty?).map { |word| word.downcase(:ascii) }
              at = words.index("unsigned")
              if at
                words.delete_at(at)
                options["unsigned"] = true
              end
              base = words.join(" ")
              rails = mapped(base, args, dialect, options)
              rails.nil? ? [name, options] : [rails, options]
            end

            # A type's arguments, as written between its parentheses: `6`, `10, 2`.
            def arguments(text) = (text.empty? ? [""] : text.split(",", -1)).map { |part| trim(part) }

            def trim(text) = text.gsub(/\A\p{White_Space}+|\p{White_Space}+\z/, "")

            def mapped(base, args, dialect, options)
              arg = ->(at) { args[at] && Values.number(args[at]) }
              sized = ->(key, value) { options[key] = value unless value.nil? }
              mysql = dialect.mysql?
              case base
              when "character varying", "varchar", "nvarchar", "character", "char", "bpchar", "nchar"
                limit = arg.call(0)
                sized.call("limit", limit) unless mysql && limit == MYSQL_DEFAULT_LIMIT
                "string"
              when "text", "clob" then "text"
              when "tinytext", "mediumtext", "longtext"
                sized.call("size", base.delete_suffix("text"))
                "text"
              when "integer", "int", "int4" then "integer"
              when "smallint", "int2"
                sized.call("limit", SMALLINT_LIMIT)
                "integer"
              when "mediumint"
                sized.call("limit", MEDIUMINT_LIMIT)
                "integer"
              when "tinyint"
                return "boolean" if mysql && args == ["1"]

                sized.call("limit", TINYINT_LIMIT)
                "integer"
              when "bigint", "int8" then "bigint"
              when "serial", "serial4" then "serial"
              when "bigserial", "serial8" then "bigserial"
              when "numeric", "decimal", "dec"
                sized.call("precision", arg.call(0))
                sized.call("scale", arg.call(1))
                "decimal"
              when "double"
                return "float" unless mysql

                sized.call("limit", DOUBLE_LIMIT)
                "float"
              when "double precision", "float8", "float" then "float"
              when "real", "float4"
                sized.call("limit", REAL_LIMIT)
                "float"
              when "boolean", "bool" then "boolean"
              when "date" then "date"
              when "time", "time without time zone"
                sized.call("precision", arg.call(0))
                "time"
              when "time with time zone", "timetz"
                sized.call("precision", arg.call(0))
                "timetz"
              when "timestamp"
                sized.call("precision", arg.call(0))
                mysql ? "timestamp" : "datetime"
              when "timestamp without time zone", "datetime"
                sized.call("precision", arg.call(0))
                "datetime"
              when "timestamp with time zone", "timestamptz"
                sized.call("precision", arg.call(0))
                "timestamptz"
              when "bytea", "blob" then "binary"
              when "varbinary", "binary"
                sized.call("limit", arg.call(0))
                "binary"
              when "tinyblob", "mediumblob", "longblob"
                sized.call("size", base.delete_suffix("blob"))
                "binary"
              when "bit"
                sized.call("limit", arg.call(0))
                "bit"
              when "bit varying", "varbit"
                sized.call("limit", arg.call(0))
                "bit_varying"
              when "interval"
                sized.call("precision", arg.call(0))
                "interval"
              when *NAMED then base
              end
            end

            # A literal as the Rails type reads it.
            def typed(literal, rails_type)
              case rails_type
              when "integer", "bigint", "serial", "bigserial" then Values.number(literal)
              when "float" then Values.float(literal) || literal
              when "decimal"
                !literal.match?(/[.eE]/) && Values.integer(literal) ? "#{literal}.0" : literal
              when "boolean" then boolean(literal)
              when "json", "jsonb" then json(literal)
              else literal
              end
            end

            def boolean(literal)
              case literal.downcase(:ascii)
              when "t", "true", "1", "y", "yes", "on" then true
              when "f", "false", "0", "n", "no", "off" then false
              else literal
              end
            end

            # The JSON `literal` holds, as `serde_json` reads it, or the literal itself when it isn't JSON or nests
            # deeper than `serde_json` reads (`JSON_NESTING`).
            def json(literal)
              value = sized(JSON.parse(literal, allow_nan: false, max_nesting: JSON_NESTING))
              # Sized after parsing, so an integer past a double's range, which serde_json refuses, is the literal too.
              finite(value) ? value : literal
            rescue JSON::ParserError
              literal
            end

            def finite(value)
              case value
              when Float then value.finite?
              when Array then value.all? { |item| finite(item) }
              when Hash then value.values.all? { |item| finite(item) }
              else true
              end
            end

            # Integers past 64 bits as `serde_json` reads them: floats.
            def sized(value)
              case value
              when Integer then value.bit_length < 64 || (value.positive? && value.bit_length == 64) ? value : value.to_f
              when Array then value.map { |item| sized(item) }
              when Hash then Ddl.sorted(value.transform_values { |item| sized(item) })
              else value
              end
            end

            # A default as schema.rb writes it: `[:none]`, `[:sequence]`, or `[:value, value]` for a literal as its
            # column's type reads it, and any other expression as `{"sql": ...}`, the dump's text.
            def default(expr, text, rails_type, array)
              if expr.is_a?(Ast::Literal)
                return [:none] if expr.value.kind == :null
                return [:value, expr.value.value] if expr.value.kind == :boolean
              end
              return [:sequence] if Values.sequence?(expr)

              found, quoted = Values.literal(expr)
              return [:value, {"sql" => text || expr.to_s}] if found.nil?
              return [:value, typed(found, rails_type)] unless quoted && array

              items = Values.array(found)
              return [:value, found] if items.nil?

              [:value, items.map { |item| item.nil? ? nil : typed(item, rails_type) }]
            end
          end
        end
      end
    end
  end
end
