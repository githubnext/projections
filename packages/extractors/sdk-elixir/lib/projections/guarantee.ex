defmodule Projections.Guarantee do
  @moduledoc """
  What a `Projections.Stage` promises the stages after it, which they may need (decision 0231): a
  value, `<extractor>/guarantee/<name>`, and optionally checks over the pipeline's context that say
  whether the promise holds. A library exports its guarantees beside its stages' names, each
  documented with what holds once it's given, and names each for that state (`internal-stripped`,
  not `strip`). Its value never equals a stage's name.

      # Once it's given, no name starts with `_`.
      stripped =
        Projections.Guarantee.new("typescript-public-api", "internal-stripped")
        |> Projections.Guarantee.checked(&(not Enum.any?(&1, fn name -> String.starts_with?(name, "_") end)))

  A stage gives it (`Projections.Stage.new(name, run, gives: [guarantee])`) or needs an earlier
  stage to give it (`needs: [guarantee]`), and a `Projections.Pipeline` enforces both.
  """

  @enforce_keys [:value]
  defstruct [:value, checks: []]

  @typedoc """
  A guarantee: its `value`, and its `checks`, each of which must hold of the context once a stage
  that gives it has run (none for a guarantee without a check).
  """
  @type t(context) :: %__MODULE__{value: String.t(), checks: [(context -> as_boolean(term()))]}
  @type t :: t(term())

  @doc """
  The guarantee `name` of the extractor `extractor`, without a check: `new("typescript-public-api",
  "internal-stripped")` has the value `"typescript-public-api/guarantee/internal-stripped"`. Each is
  lowercase words joined by hyphens, starting with a letter, as a stage's namespace and name are;
  raises `ArgumentError`, with the SDK contract's words, when one isn't.
  """
  @spec new(String.t(), String.t()) :: t()
  def new(extractor, name) do
    unless Projections.Namespace.name?(extractor) and Projections.Namespace.name?(name) do
      raise ArgumentError,
            Projections.Words.say(:guarantee_name, extractor: shown(extractor), name: shown(name))
    end

    %__MODULE__{value: "#{extractor}/guarantee/#{name}"}
  end

  @doc """
  `guarantee`, checked: once a stage that gives it has run, `check` says whether its promise holds
  of the context, and the run fails, naming the stage, when it doesn't. Give one where it's cheap
  and meaningful. Checked again, each check must hold.
  """
  @spec checked(t(context), (context -> as_boolean(term()))) :: t(context) when context: var
  def checked(%__MODULE__{checks: checks} = guarantee, check) when is_function(check, 1),
    do: %{guarantee | checks: checks ++ [check]}

  @doc "Whether each of `guarantee`'s checks holds of `context`; one without a check always holds."
  @spec holds?(t(context), context) :: boolean() when context: var
  def holds?(%__MODULE__{checks: checks}, context), do: Enum.all?(checks, & &1.(context))

  # What the contract's words say of a name that isn't a string: it as Elixir inspects it.
  defp shown(name) when is_binary(name), do: name
  defp shown(name), do: inspect(name)
end
