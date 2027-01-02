defmodule Projections.Stage do
  @moduledoc """
  A named step of a `Projections.Pipeline`: a function from the pipeline's context to the context
  the next stage gets. Stages are named `owner/step` (`acme/read`), so a team composes its own
  beside a built-in's by name. A stage may say what it requires of earlier stages and what it
  promises later ones as `Projections.Guarantee`s (decision 0231): it `needs` one an earlier stage
  `gives`, rather than relying on the order or names of the stages.
  """

  alias Projections.{Guarantee, GuaranteeBrokenError}

  @enforce_keys [:name, :run]
  defstruct [:name, :run, gives: [], needs: []]

  @typedoc """
  A stage: its `name`, what it `run`s, the guarantees it `gives` the stages after it and the values
  of those it `needs` a stage before it to give.
  """
  @type t(context) :: %__MODULE__{
          name: String.t(),
          run: (context -> context),
          gives: [Guarantee.t(context)],
          needs: [String.t()]
        }
  @type t :: t(term())

  @doc """
  A stage's name, to give a library's stages as functions: `key` under `namespace`, so
  `name("prisma", "tables")` is `"prisma/tables"`. Names are public API, and the namespace keeps two
  extractors' stages apart when a pipeline composes both. Raises `ArgumentError` on a namespace or
  key that isn't lowercase words joined by hyphens.
  """
  @spec name(String.t(), String.t()) :: String.t()
  def name(namespace, key) do
    unless Projections.Namespace.name?(namespace),
      do: raise(ArgumentError, "Invalid stage namespace #{Projections.Words.quoted(namespace)}")

    unless Projections.Namespace.name?(key),
      do: raise(ArgumentError, "Invalid stage name #{Projections.Words.quoted(key)}")

    "#{namespace}/#{key}"
  end

  @typedoc "What a stage gives the stages after it, or needs a stage before it to give."
  @type option(context) :: {:gives, [Guarantee.t(context)]} | {:needs, [Guarantee.t()]}

  @doc """
  The stage `name`, which runs `run` on the context and gives the next stage what it returns. With
  `gives: [guarantee]` it promises the stages after it each guarantee (a `Projections.Guarantee`),
  whose checks run once it has; with `needs: [guarantee]` it needs a stage before it to give each.
  """
  @spec new(String.t(), (context -> context), [option(context)]) :: t(context) when context: var
  def new(name, run, options \\ [])

  def new(name, run, options)
      when is_binary(name) and name != "" and is_function(run, 1) and is_list(options) do
    options = Keyword.validate!(options, gives: [], needs: [])

    %__MODULE__{
      name: name,
      run: run,
      gives: guarantees(options, :gives),
      needs: options |> guarantees(:needs) |> Enum.map(& &1.value)
    }
  end

  def new(name, run, _options) do
    raise ArgumentError,
          "A stage needs a name, a nonempty string, and a function of one context, not #{inspect(name)} and #{inspect(run)}"
  end

  @doc """
  Checks each guarantee `stage` gives that has a check, once it has run over `context`: raises
  `Projections.GuaranteeBrokenError`, naming the stage, when one doesn't hold. `Projections.Pipeline.run/2`
  calls it after each stage; a library that runs a stage itself, rather than through a pipeline,
  calls it after the stage.
  """
  @spec check_given(t(context), context) :: :ok when context: var
  def check_given(%__MODULE__{name: name, gives: gives}, context) do
    case Enum.find(gives, &(not Guarantee.holds?(&1, context))) do
      nil -> :ok
      broken -> raise GuaranteeBrokenError, stage: name, guarantee: broken.value
    end
  end

  # What a stage's options declare it gives or needs (`key`): a list of guarantees.
  defp guarantees(options, key) do
    case Keyword.fetch!(options, key) do
      declared when is_list(declared) ->
        Enum.map(declared, fn
          %Guarantee{} = guarantee -> guarantee
          other -> raise ArgumentError, not_guarantees(key, other)
        end)

      other ->
        raise ArgumentError, not_guarantees(key, other)
    end
  end

  defp not_guarantees(key, given),
    do:
      "A stage's #{key} is a list of guarantees, as Projections.Guarantee.new/2 makes them, not #{inspect(given)}"
end

defmodule Projections.Pipeline do
  @moduledoc """
  Named stages run in order over a context of the library's own type, each taking the context the
  one before it returned:

      pipeline =
        Projections.Pipeline.new([
          Projections.Stage.new("acme/read", &read/1),
          Projections.Stage.new("acme/draw", &draw/1)
        ])

      pipeline
      |> Projections.Pipeline.insert_after("acme/read", [Projections.Stage.new("team/filter", &filter/1)])
      |> Projections.Pipeline.run(context)

  A team extends a pipeline by name: `insert_before/3`, `insert_after/3`, `replace/3` and `without/2` each
  return a new pipeline. One that names a stage the pipeline doesn't have, or would leave it two
  stages with one name, raises `ArgumentError` before any stage runs. A stage that fails raises
  `Projections.StageFailedError`, which names it.

  A stage says what it requires of earlier stages and what it promises later ones as
  `Projections.Guarantee`s (decision 0231):

      stripped = Projections.Guarantee.new("typescript-public-api", "internal-stripped")

      Projections.Pipeline.new([
        Projections.Stage.new("typescript-public-api/strip", &strip/1, gives: [stripped]),
        Projections.Stage.new("acme/report", &report/1, needs: [stripped])
      ])

  `check/1`, which `run/2` calls before any stage runs, raises `ArgumentError` when a stage needs a
  guarantee no stage before it gives, and `replace/3` when the replacement doesn't give each
  guarantee the stage it replaces gave. Once a stage that gives a guarantee with a check has run,
  the check runs, and raises `Projections.GuaranteeBrokenError`, naming the stage, when it finds
  the promise doesn't hold. A stage that declares none is checked for none.
  """

  alias Projections.{Guarantee, Stage, StageFailedError, Words}

  defstruct stages: []

  @type t(context) :: %__MODULE__{stages: [Stage.t(context)]}
  @type t :: t(term())

  @doc "A pipeline of `stages`, in order; raises `ArgumentError` when two have one name."
  @spec new([Stage.t(context)]) :: t(context) when context: var
  def new(stages) when is_list(stages) do
    names = Enum.map(stages, fn %Stage{name: name} -> name end)

    case names -- Enum.uniq(names) do
      [] ->
        %__MODULE__{stages: stages}

      [twice | _] ->
        raise ArgumentError,
              Words.say(:stage_duplicate, name: twice, stages: Enum.join(names, ", "))
    end
  end

  @doc "The stages' names, in order."
  @spec names(t()) :: [String.t()]
  def names(%__MODULE__{stages: stages}), do: Enum.map(stages, & &1.name)

  @doc "The pipeline with `stages` before the stage `name`."
  @spec insert_before(t(context), String.t(), [Stage.t(context)]) :: t(context) when context: var
  def insert_before(pipeline, name, stages),
    do: insert(pipeline, index(pipeline, name, "before"), stages)

  @doc "The pipeline with `stages` after the stage `name`."
  @spec insert_after(t(context), String.t(), [Stage.t(context)]) :: t(context) when context: var
  def insert_after(pipeline, name, stages),
    do: insert(pipeline, index(pipeline, name, "after") + 1, stages)

  @doc """
  The pipeline with `stage` in place of the stage `name`. Raises `ArgumentError` when it has no such
  stage, then when it would have a name twice, then when `stage` doesn't give each guarantee the
  one it replaces gave. A guarantee `stage` gives without a check keeps every check the replaced
  stage declared of it, each of which must hold, so a wrapper that skips the stage it wraps is
  still found out.
  """
  @spec replace(t(context), String.t(), Stage.t(context)) :: t(context) when context: var
  def replace(%__MODULE__{stages: stages} = pipeline, name, %Stage{} = stage) do
    at = index(pipeline, name, "in place of")

    # A name twice fails before a guarantee the replacement drops: a composition's names come first.
    new(List.replace_at(stages, at, stage))
    new(List.replace_at(stages, at, kept(Enum.at(stages, at), stage)))
  end

  @doc "The pipeline without the stage `name`."
  @spec without(t(context), String.t()) :: t(context) when context: var
  def without(%__MODULE__{stages: stages} = pipeline, name),
    do: new(List.delete_at(stages, index(pipeline, name, "without")))

  @doc """
  Raises `ArgumentError`, with the SDK contract's words, when a stage needs a guarantee no stage
  before it gives: the first such need, in the order the stages run, naming the first stage after
  it that gives it, if one does. `run/2` checks it before any stage runs, so no other failure comes
  first.
  """
  @spec check(t()) :: :ok
  def check(%__MODULE__{stages: stages}) do
    case unmet(stages) do
      nil -> :ok
      failure -> raise ArgumentError, failure
    end
  end

  @doc """
  Checks the pipeline (`check/1`), then runs each stage in order on `context`, each given what the
  one before it returned; returns what the last returns. A stage that raises, throws or exits
  raises `Projections.StageFailedError` naming it, its `cause` what it raised (or `{kind, value}`
  for a value it threw or an exit). Once a stage has run, a guarantee it gives whose check finds
  it doesn't hold raises `Projections.GuaranteeBrokenError` (`Projections.Stage.check_given/2`).
  """
  @spec run(t(context), context) :: context when context: var
  def run(%__MODULE__{stages: stages} = pipeline, context) do
    check(pipeline)

    Enum.reduce(stages, context, fn %Stage{name: name, run: run} = stage, context ->
      ran =
        try do
          run.(context)
        rescue
          error -> reraise StageFailedError, [stage: name, cause: error], __STACKTRACE__
        catch
          kind, value when kind in [:throw, :exit] ->
            reraise StageFailedError, [stage: name, cause: {kind, value}], __STACKTRACE__
        end

      Stage.check_given(stage, ran)
      ran
    end)
  end

  defp insert(%__MODULE__{stages: stages}, at, added) do
    Enum.each(added, fn %Stage{} -> :ok end)
    {before, after_it} = Enum.split(stages, at)
    new(before ++ added ++ after_it)
  end

  defp index(%__MODULE__{} = pipeline, name, place) do
    Enum.find_index(pipeline.stages, &(&1.name == name)) ||
      raise ArgumentError,
            Words.say(:stage_missing,
              place: place,
              name: name,
              stages: Enum.join(names(pipeline), ", ")
            )
  end

  # Whether `stage` gives the guarantee whose value is `value`.
  defp gives?(%Stage{gives: gives}, value), do: Enum.any?(gives, &(&1.value == value))

  # The SDK contract's words for the first of `stages` that needs a guarantee no stage before it gives, in the order
  # they run; nil when each need is met.
  defp unmet(stages) do
    stages
    |> Enum.with_index()
    |> Enum.find_value(fn {stage, at} ->
      {earlier, [_stage | later]} = Enum.split(stages, at)

      case Enum.find(stage.needs, fn need -> not Enum.any?(earlier, &gives?(&1, need)) end) do
        nil -> nil
        need -> unmet_need(stage, need, Enum.find(later, &gives?(&1, need)))
      end
    end)
  end

  # The words for `stage`'s `need`, which no stage before it gives, and the first stage after it that does, if any.
  defp unmet_need(stage, need, nil),
    do: Words.say(:guarantee_not_given, stage: stage.name, guarantee: need)

  defp unmet_need(stage, need, giver),
    do: Words.say(:guarantee_given_later, stage: stage.name, guarantee: need, giver: giver.name)

  # `stage`, in place of `replaced`: each guarantee it gives without a check keeps every check `replaced` declares of
  # it. Raises, with the SDK contract's words, when it doesn't give each guarantee `replaced` gave.
  defp kept(%Stage{} = replaced, %Stage{} = stage) do
    case Enum.find(replaced.gives, &(not gives?(stage, &1.value))) do
      nil ->
        %{stage | gives: Enum.map(stage.gives, &keep(&1, replaced))}

      dropped ->
        raise ArgumentError,
              Words.say(:guarantee_dropped,
                stage: stage.name,
                replaced: replaced.name,
                guarantee: dropped.value
              )
    end
  end

  defp keep(%Guarantee{value: value, checks: []} = given, %Stage{gives: gives}) do
    checks = for %Guarantee{value: ^value, checks: checks} <- gives, check <- checks, do: check
    %{given | checks: checks}
  end

  defp keep(%Guarantee{} = given, _replaced), do: given
end
