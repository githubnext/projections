# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # A top-level statement of a schema file, as a declaration reads it: the statement (an `Ruby::Expr`, with its
        # line and text), the call it makes (its name, arguments, options and block), and the application's
        # inflections, which name the columns Rails' defaults derive from a table.
        Invocation = Data.define(:expr, :call, :inflections)

        # How a statement of the schema DSL is read into a schema file's `Dump`: anything that responds to `call`,
        # given the dump and the `Invocation`. A statement it can't read it skips (`Dump#skip`); an error it raises
        # fails the extraction.
        class Declaration
          def initialize(read = nil, &block)
            raise ArgumentError, "A declaration needs a reader or a block, not both" if read && block

            @read = read || block
            raise ArgumentError, "A declaration needs a reader that responds to call" unless @read.respond_to?(:call)
          end

          # Reads `invocation` into `dump`.
          def call(dump, invocation)
            @read.call(dump, invocation)
          end
        end

        # The schema DSL a `db/schema.rb` is read with: each top-level statement's `Declaration`, by the statement's
        # name. `Dsl.active_record` is Active Record's schema dumper's own (and Scenic's views); a gem's statements, or
        # a team's, are declarations of its own beside them. A statement it has none for is listed in
        # `metadata.skipped`.
        class Dsl
          # Active Record's: `create_table`, `add_index`, `add_check_constraint`, `add_foreign_key`, `create_enum` and
          # `enable_extension`, and Scenic's `create_view`.
          def self.active_record
            dsl = new
            {
              "create_table" => :create_table, "enable_extension" => :enable_extension, "create_enum" => :create_enum,
              "create_view" => :create_view, "add_index" => :add_index,
              "add_check_constraint" => :add_check_constraint, "add_foreign_key" => :add_foreign_key
            }.each { |name, reader| dsl.define(name, Declaration.new(Declarations.method(reader))) }
            dsl
          end

          # A DSL of `declarations`, each defined as `define` defines it: its name a string, and its declaration checked.
          def initialize(declarations = {})
            @declarations = {}
            declarations.each { |name, declaration| define(name, declaration) }
          end

          # Defines the statement `name` (a `Declaration`, or one made of the block), replacing any declaration it had;
          # answers the DSL. Anything else raises `ArgumentError` here, whether or not a revision uses it.
          def define(name, declaration = nil, &block)
            raise ArgumentError, "A statement is a Declaration or a block, not both" if declaration && block
            if declaration && !declaration.is_a?(Declaration)
              raise ArgumentError, "A statement is a Schema::Declaration (Schema::Declaration.new { ... }) or a block, not a #{declaration.class}"
            end

            @declarations[name.to_s] = declaration || Declaration.new(&block)
            self
          end

          # Removes the statement `name`, so its uses are skipped; answers the DSL.
          def remove(name)
            @declarations.delete(name.to_s)
            self
          end

          # The declaration of `name`, or nil.
          def [](name)
            @declarations[name.to_s]
          end

          # The names of its statements, in byte order.
          def names
            @declarations.keys.sort
          end

          # A copy (`dup`) has declarations of its own, to define more in without changing this one's.
          def initialize_copy(other)
            super
            @declarations = @declarations.dup
          end
        end
      end
    end
  end
end
