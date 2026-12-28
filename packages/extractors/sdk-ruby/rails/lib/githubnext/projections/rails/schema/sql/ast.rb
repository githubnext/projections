# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # What the parser reads a statement as, as far as reading a dump needs it, and each expression and type written
          # back as sqlparser's `Display` writes it: a default or check the statement's own text can't give back is
          # written so.
          module Ast
            module_function

            # `value` inside `quote`s, each lone quote doubled: one already doubled, or after a backslash, stays.
            def escape_quoted(value, quote)
              escaped = +""
              chars = value.chars
              at = 0
              previous = nil
              while at < chars.length
                char = chars[at]
                if char == quote && previous != "\\"
                  if chars[at + 1] == quote
                    escaped << char << chars[at + 1]
                    previous = chars[at + 1]
                    at += 2
                    next
                  end
                  escaped << char << char
                else
                  escaped << char
                end
                previous = char
                at += 1
              end
              escaped
            end

            def escape_escaped(value)
              value.gsub(/['\\\n\t\r]/) { |char| {"'" => "\\'", "\\" => "\\\\", "\n" => "\\n", "\t" => "\\t", "\r" => "\\r"}[char] }
            end

            def comma(items) = items.map(&:to_s).join(", ")

            # An identifier: its value, its quote (nil when unquoted) and the line it is on.
            Ident = Data.define(:value, :quote, :line) do
              def to_s
                case quote
                when nil then value
                when "[" then "[#{value}]"
                else "#{quote}#{Ast.escape_quoted(value, quote)}#{quote}"
                end
              end
            end

            # A name of identifiers joined by dots: `public.users`.
            ObjectName = Data.define(:parts) do
              def to_s = parts.map(&:to_s).join(".")
            end

            # A type: its text as sqlparser writes it (`CHARACTER VARYING(255)`, `public."Status"[]`), its kind
            # (`:custom` for a type the parser doesn't know, `:array`, else `:known`), a custom type's name and an
            # array's element type.
            DataType = Data.define(:text, :kind, :name, :element) do
              def to_s = text

              # The user-defined type it is, or its array's element is, by name.
              def custom
                case kind
                when :custom then name
                when :array then element&.custom
                end
              end
            end

            # A literal: its kind (`:number`, `:string`, `:double_string`, `:escaped`, `:national`, `:hex`, `:boolean`,
            # `:null`, `:dollar`, ...), its value and, for a number, whether it has a `L` suffix, for a dollar-quoted
            # string, its tag.
            Value = Data.define(:kind, :value, :extra) do
              def to_s
                case kind
                when :number then extra ? "#{value}L" : value
                when :string then "'#{Ast.escape_quoted(value, "'")}'"
                when :double_string then "\"#{Ast.escape_quoted(value, '"')}\""
                when :dollar then extra ? "$#{extra}$#{value}$#{extra}$" : "$$#{value}$$"
                when :escaped then "E'#{Ast.escape_escaped(value)}'"
                when :unicode then "U&'#{value}'"
                when :national then "N'#{Ast.escape_quoted(value, "'")}'"
                when :hex then "X'#{Ast.escape_quoted(value, "'")}'"
                when :byte_string then "B'#{Ast.escape_quoted(value, "'")}'"
                when :byte_string_double then "B\"#{Ast.escape_quoted(value, '"')}\""
                when :boolean then value ? "true" : "false"
                when :null then "NULL"
                else value.to_s
                end
              end

              # Whether it is quoted text.
              def text? = %i[string double_string escaped national].include?(kind)
            end

            Identifier = Data.define(:ident) do
              def to_s = ident.to_s
            end

            CompoundIdentifier = Data.define(:idents) do
              def to_s = idents.map(&:to_s).join(".")
            end

            Wildcard = Data.define(:prefix) do
              def to_s = prefix ? "#{prefix}.*" : "*"
            end

            Literal = Data.define(:value) do
              def to_s = value.to_s
            end

            TypedString = Data.define(:data_type, :value) do
              def to_s = "#{data_type} #{value}"
            end

            # An operator before its operand: `-`, `+`, `NOT`, `~` and PostgreSQL's own.
            UnaryOp = Data.define(:op, :expr) do
              # The characters an operator starts with: a minus before one is set apart, `- -1`.
              OPERATOR_CHARS = "+-*/<>=~!@%#^&|"

              def to_s
                case op
                when "NOT", "~", "|/", "||/", "@" then "#{op} #{expr}"
                when "-", "!"
                  text = expr.to_s
                  !text.empty? && OPERATOR_CHARS.include?(text[0]) ? "#{op} #{text}" : "#{op}#{text}"
                when "postfix!" then expr.is_a?(UnaryOp) && expr.op == "postfix!" ? "#{expr} !" : "#{expr}!"
                else "#{op}#{expr}"
                end
              end
            end

            BinaryOp = Data.define(:left, :op, :right) do
              def to_s = "#{left} #{op} #{right}"
            end

            # `<left> <op> ANY (<right>)`, and `ALL`, `SOME`.
            Quantified = Data.define(:left, :op, :quantifier, :right) do
              def to_s
                right.is_a?(Subquery) ? "#{left} #{op} #{quantifier}#{right}" : "#{left} #{op} #{quantifier}(#{right})"
              end
            end

            # `<expr> IS NULL`, `IS NOT TRUE`, ...: the words after the expression.
            Is = Data.define(:expr, :words) do
              def to_s = "#{expr} #{words}"
            end

            IsDistinct = Data.define(:left, :negated, :right) do
              def to_s = "#{left} IS #{negated ? 'NOT ' : ''}DISTINCT FROM #{right}"
            end

            In = Data.define(:expr, :negated, :list, :subquery) do
              def to_s
                target = subquery ? "(#{subquery})" : "(#{Ast.comma(list)})"
                "#{expr} #{negated ? 'NOT ' : ''}IN #{target}"
              end
            end

            Between = Data.define(:expr, :negated, :low, :high) do
              def to_s = "#{expr} #{negated ? 'NOT ' : ''}BETWEEN #{low} AND #{high}"
            end

            # `LIKE`, `ILIKE` and `SIMILAR TO`, with an `ESCAPE`.
            Like = Data.define(:expr, :negated, :operator, :any, :pattern, :escape) do
              def to_s
                not_word = negated ? "NOT " : ""
                any_word = any ? "ANY " : ""
                tail = escape ? " ESCAPE #{escape}" : ""
                "#{expr} #{not_word}#{operator} #{any_word}#{pattern}#{tail}"
              end
            end

            RLike = Data.define(:expr, :negated, :regexp, :pattern) do
              def to_s = "#{expr} #{negated ? 'NOT ' : ''}#{regexp ? 'REGEXP' : 'RLIKE'} #{pattern}"
            end

            # A cast: `kind` is `:double_colon` (`x::text`), `:cast`, `:try_cast` or `:safe_cast`.
            Cast = Data.define(:kind, :expr, :data_type) do
              def to_s
                case kind
                when :double_colon then "#{expr}::#{data_type}"
                when :cast then data_type.text.empty? ? "CAST(#{expr} AS)" : "CAST(#{expr} AS #{data_type})"
                when :try_cast then "TRY_CAST(#{expr} AS #{data_type})"
                else "SAFE_CAST(#{expr} AS #{data_type})"
                end
              end
            end

            AtTimeZone = Data.define(:timestamp, :zone) do
              def to_s = "#{timestamp} AT TIME ZONE #{zone}"
            end

            Collate = Data.define(:expr, :collation) do
              def to_s = "#{expr} COLLATE #{collation}"
            end

            Nested = Data.define(:expr) do
              def to_s = "(#{expr})"
            end

            Tuple = Data.define(:exprs) do
              def to_s = "(#{Ast.comma(exprs)})"
            end

            ArrayLiteral = Data.define(:elements, :named) do
              def to_s = "#{named ? 'ARRAY' : ''}[#{Ast.comma(elements)}]"
            end

            # A subscript after an expression: `a[1]`, `a[1:2]`.
            Subscript = Data.define(:root, :subscripts) do
              def to_s = "#{root}#{subscripts.join}"
            end

            # A function call: its name, its arguments (nil without parentheses, as `CURRENT_TIMESTAMP` is written, or
            # the text inside them) and what follows them (`FILTER (WHERE ...)`, `OVER (...)`).
            Function = Data.define(:name, :arguments, :suffix) do
              def to_s = "#{name}#{arguments.nil? ? '' : "(#{arguments})"}#{suffix}"
            end

            Case = Data.define(:operand, :conditions, :otherwise) do
              def to_s
                text = +"CASE"
                text << " #{operand}" if operand
                conditions.each { |(condition, result)| text << " WHEN #{condition} THEN #{result}" }
                text << " ELSE #{otherwise}" if otherwise
                text << " END"
              end
            end

            Exists = Data.define(:negated, :query) do
              def to_s = "#{negated ? 'NOT ' : ''}EXISTS (#{query})"
            end

            Subquery = Data.define(:query) do
              def to_s = "(#{query})"
            end

            # Any other expression, by the text sqlparser writes for it.
            Written = Data.define(:text) do
              def to_s = text
            end

            # A query, by its text as written: read to know it parses, never written back.
            Query = Data.define(:text) do
              def to_s = text
            end

            # One column of a key's, index's or exclusion's list: its expression, its operator class, its order
            # (`"ASC"`, `"DESC"` or nil) and whether NULLs sort first (nil when it doesn't say).
            IndexColumn = Data.define(:expr, :operator_class, :order, :nulls_first) do
              def to_s
                text = expr.to_s
                text += " #{operator_class}" if operator_class
                text += " #{order}" if order
                text += nulls_first ? " NULLS FIRST" : " NULLS LAST" unless nulls_first.nil?
                text
              end
            end

            # A column's option, and the name `CONSTRAINT <name>` gives it.
            ColumnOption = Data.define(:name, :kind, :value)

            ColumnDef = Data.define(:name, :data_type, :options)

            # `DEFERRABLE`, `INITIALLY DEFERRED`: nil, true or false; `:deferred`, `:immediate` or nil.
            Characteristics = Data.define(:deferrable, :initially)

            # A table constraint: its kind (`:primary_key`, `:unique`, `:foreign_key`, `:check`, `:index`,
            # `:fulltext`, `:spatial`, `:exclude`) and its parts.
            Constraint = Data.define(:kind, :name, :index_name, :columns, :foreign_table, :referred_columns, :on_delete,
                                     :on_update, :characteristics, :expr, :using, :nulls_not_distinct, :elements,
                                     :where) do
              def initialize(kind:, name: nil, index_name: nil, columns: [], foreign_table: nil, referred_columns: [],
                             on_delete: nil, on_update: nil, characteristics: nil, expr: nil, using: nil,
                             nulls_not_distinct: false, elements: [], where: nil)
                super
              end
            end

            # A table option: `:comment` (with its text), `:key_value` (`DEFAULT CHARSET=utf8mb4`), `:named` (mysqldump's
            # `ENGINE=InnoDB`) or `:other`, by its text.
            TableOption = Data.define(:kind, :key, :value)

            CreateTable = Data.define(:name, :if_not_exists, :temporary, :unlogged, :columns, :constraints, :query,
                                      :like, :clone, :options, :comment, :sqlite_options)

            AlterTable = Data.define(:name, :operations)

            # An `ALTER TABLE` operation: `:add_constraint` (`constraint`, `not_valid`), `:set_default`
            # (`column`, `value`) or `:add_generated` (`column`).
            AlterOperation = Data.define(:kind, :column, :constraint, :not_valid, :value)

            CreateIndex = Data.define(:name, :table_name, :unique, :if_not_exists, :using, :columns, :include,
                                      :predicate, :nulls_distinct)

            CreateView = Data.define(:name, :materialized, :or_replace, :if_not_exists)

            CreateEnum = Data.define(:name, :labels)

            CreateExtension = Data.define(:name)

            # `COMMENT ON <object_type> <object_name> IS <comment>`; `comment` is nil for `IS NULL`.
            Comment = Data.define(:object_type, :object_name, :comment)

            # `INSERT INTO <table>`: its table and the rows of its `VALUES`, nil for another source.
            Insert = Data.define(:table, :rows)

            # A statement the parser reads that reading a dump doesn't apply.
            Other = Data.define(:kind)
          end
        end
      end
    end
  end
end
