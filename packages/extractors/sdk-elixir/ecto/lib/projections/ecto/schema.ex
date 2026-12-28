defmodule Projections.Ecto.Defaults do
  @moduledoc """
  The module attributes that configure the schemas after them: `@primary_key`,
  `@foreign_key_type`, `@timestamps_opts` and `@schema_prefix`, and, for a `__using__` macro, the
  aliases its quoted code adds (short name to module) and the modules it uses in turn.

  A primary key is `:none` (`@primary_key false`) or `{name, type, options}`, its type and options
  as written.
  """

  defstruct primary_key: nil,
            foreign_key_type: nil,
            timestamps: [],
            prefix: nil,
            aliases: [],
            uses: []

  @type primary_key :: :none | {String.t(), String.t(), [{String.t(), String.t()}]}

  @type t :: %__MODULE__{
          primary_key: primary_key() | nil,
          foreign_key_type: String.t() | nil,
          timestamps: [{String.t(), String.t()}],
          prefix: String.t() | nil,
          aliases: [{String.t(), String.t()}],
          uses: [String.t()]
        }
end

defmodule Projections.Ecto.Column do
  @moduledoc """
  A column a schema declares: its `name` in the database (the field's `source:`, else its own
  name), the schema `field` when that isn't the column's name, its Ecto `type` as written
  (`:string`, `{:array, :string}`, `Ecto.Enum`, `embeds_one MyApp.Address`), whether it is in the
  primary key, its `default` and `Ecto.Enum` `values` as written, the `association` that defines
  it (`belongs_to :customer`), its other `options` as written, the `conditions` it is declared under
  (`if Mix.env() == :dev`, `within feature_flag`), and its line.
  """

  @enforce_keys [:name, :type, :line]
  defstruct name: nil,
            field: nil,
            type: nil,
            primary_key: false,
            default: nil,
            values: nil,
            association: nil,
            options: [],
            conditions: [],
            line: nil

  @type t :: %__MODULE__{
          name: String.t(),
          field: String.t() | nil,
          type: String.t(),
          primary_key: boolean(),
          default: String.t() | nil,
          values: String.t() | nil,
          association: String.t() | nil,
          options: [{String.t(), String.t()}],
          conditions: [String.t()],
          line: pos_integer()
        }
end

defmodule Projections.Ecto.Association do
  @moduledoc """
  An association a schema declares: its `kind` (`:belongs_to`, `:has_one`, `:has_many`,
  `:many_to_many`, `:embeds_one` or `:embeds_many`), its `name`, the related schema module with
  aliases expanded (`nil` for `through:`), its `foreign_key` (on this table for `belongs_to`, on
  the related one for `has_one` and `has_many`), the column it `references` when `references:`
  names it, `many_to_many`'s `join_through` as written, its declaration on one line, and its line.
  """

  @enforce_keys [:kind, :name, :text, :line]
  defstruct [:kind, :name, :target, :foreign_key, :references, :join_through, :text, :line]

  @type kind :: :belongs_to | :has_one | :has_many | :many_to_many | :embeds_one | :embeds_many

  @type t :: %__MODULE__{
          kind: kind(),
          name: String.t(),
          target: String.t() | nil,
          foreign_key: String.t() | nil,
          references: String.t() | nil,
          join_through: String.t() | nil,
          text: String.t(),
          line: pos_integer()
        }

  @doc "The Ecto macro an association kind is declared with: `belongs_to`, `has_many`…"
  @spec macro_name(kind()) :: String.t()
  def macro_name(kind), do: Atom.to_string(kind)
end

defmodule Projections.Ecto.Schema do
  @moduledoc """
  One `schema` or `embedded_schema`: its module, its table (`nil` for an embedded schema), its
  prefix, its columns and associations in the order declared, the statements in its block that
  aren't Ecto's (`unread`, each `{line, text}`), and the file and line it is declared at.
  """

  alias Projections.Elixir.Expr

  @enforce_keys [:module, :source, :line]
  defstruct module: nil,
            table: nil,
            prefix: nil,
            columns: [],
            associations: [],
            unread: [],
            source: nil,
            line: nil

  @type t :: %__MODULE__{
          module: String.t(),
          table: String.t() | nil,
          prefix: String.t() | nil,
          columns: [Projections.Ecto.Column.t()],
          associations: [Projections.Ecto.Association.t()],
          unread: [{pos_integer(), String.t()}],
          source: String.t(),
          line: pos_integer()
        }

  @doc "`schema` with `statement` listed among its `unread` statements, compacted: it isn't Ecto's."
  @spec unread(t(), Expr.t()) :: t()
  def unread(%__MODULE__{} = schema, %Expr{} = statement),
    do: %{schema | unread: schema.unread ++ [{statement.line, Expr.compact(statement)}]}

  @doc "`schema` with `column` after its columns."
  @spec add_column(t(), Projections.Ecto.Column.t()) :: t()
  def add_column(%__MODULE__{} = schema, column),
    do: %{schema | columns: schema.columns ++ [column]}

  @doc "`schema` with `association` after its associations."
  @spec add_association(t(), Projections.Ecto.Association.t()) :: t()
  def add_association(%__MODULE__{} = schema, association),
    do: %{schema | associations: schema.associations ++ [association]}
end

defmodule Projections.Ecto.Within do
  @moduledoc """
  What a schema block's statement is read in: the module attributes that configure its schema
  (`Projections.Ecto.Defaults`), the aliases in scope (short name to module) and the conditions it
  is under (`if Mix.env() == :dev`, `within feature :billing`).
  """

  @enforce_keys [:defaults, :aliases, :conditions]
  defstruct [:defaults, :aliases, :conditions]

  @type t :: %__MODULE__{
          defaults: Projections.Ecto.Defaults.t(),
          aliases: %{String.t() => String.t()},
          conditions: [String.t()]
        }
end

defmodule Projections.Ecto.Invocation do
  @moduledoc """
  One use of a macro in a schema block: the statement, the macro's name, its arguments and its `do`
  block.
  """

  @enforce_keys [:statement, :name, :args, :block]
  defstruct [:statement, :name, :args, :block]

  @type t :: %__MODULE__{
          statement: Projections.Elixir.Expr.t(),
          name: String.t(),
          args: [Projections.Elixir.arg()],
          block: Projections.Elixir.Block.t() | nil
        }
end
