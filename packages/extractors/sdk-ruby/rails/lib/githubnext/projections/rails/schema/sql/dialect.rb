# frozen_string_literal: true

require "strscan"

module GitHubNext
  module Projections
    module Rails
      module Schema
        module Sql
          # The database a dump is from, and how its tool writes SQL: what starts and continues a name, how a name is
          # quoted, and which literals, comments and operators it writes.
          class Dialect
            attr_reader :name

            def initialize(name)
              @name = name
            end

            POSTGRES = new("postgresql")
            MYSQL = new("mysql")
            SQLITE = new("sqlite")

            def postgres? = equal?(POSTGRES)
            def mysql? = equal?(MYSQL)
            def sqlite? = equal?(SQLITE)

            # The database a dump is from, by what only its own tool writes: pg_dump's `pg_catalog`, mysqldump's
            # backticks and `ENGINE=`, PostgreSQL's `::` casts, SQLite's `AUTOINCREMENT`, `sqlite_` tables and quoted
            # `IF NOT EXISTS` names; PostgreSQL otherwise.
            def self.of_dump(source)
              code = code(source)
              if code.include?("pg_catalog") then POSTGRES
              elsif code.include?("`") || code.include?("ENGINE=") then MYSQL
              elsif code.include?("::") then POSTGRES
              elsif code.include?("AUTOINCREMENT") || code.include?("sqlite_") || code.include?('IF NOT EXISTS "')
                SQLITE
              else POSTGRES
              end
            end

            # The source without its comments, string literals and PostgreSQL dollar-quoted bodies. MySQL's `/*!...*/`
            # comments hold statements mysqldump runs, so they stay.
            def self.code(source)
              scanner = StringScanner.new(source)
              code = +""
              until scanner.eos?
                if scanner.skip(/--[^\n]*/) then next
                elsif scanner.skip(%r{/\*(?!!)})
                  scanner.skip_until(%r{\*/}) || scanner.terminate
                elsif scanner.skip(/'/)
                  scanner.skip(/(?:\\.|''|[^'\\])*'/m) || scanner.terminate
                elsif (tag = scanner.scan(/\$(?![0-9])[A-Za-z0-9_]*\$/))
                  scanner.skip_until(Regexp.new(Regexp.escape(tag))) || scanner.terminate
                else
                  code << (scanner.scan(%r{[^-/'$]+}) || scanner.getch)
                end
              end
              code
            end

            # Whether its table names match whatever their case: SQLite's do.
            def case_insensitive_tables? = sqlite?

            # Whether its column, index and constraint names match whatever their case: MySQL's and SQLite's do.
            def case_insensitive_columns? = sqlite? || mysql?

            # The schema a name is in when it names none, which names leave out: PostgreSQL's `public`, SQLite's
            # `main`.
            def default_schema
              if postgres? then "public"
              elsif sqlite? then "main"
              end
            end

            def identifier_start?(char)
              if postgres? then char.match?(/\p{Alphabetic}|_/) || !char.ascii_only?
              elsif mysql? then char.match?(/\p{Alphabetic}|[_$@]/) || !char.ascii_only?
              else char.match?(/[A-Za-z_]/) || char.ord >= 0x80
              end
            end

            def identifier_part?(char)
              if postgres? then char.match?(/\p{Alphabetic}|[0-9$_]/) || !char.ascii_only?
              elsif mysql? then identifier_start?(char) || char.match?(/[0-9]/)
              else identifier_start?(char) || char.match?(/[0-9$]/)
              end
            end

            def delimited_identifier_start?(char)
              if postgres? then char == '"'
              elsif mysql? then char == "`"
              else ["`", '"', "["].include?(char)
              end
            end

            # The characters a PostgreSQL operator of its own may hold: `@@@`, `<->`.
            def custom_operator_part?(char)
              postgres? && "+-*/<>=~!@#%^&|`?".include?(char)
            end
          end
        end
      end
    end
  end
end
