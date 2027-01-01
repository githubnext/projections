defmodule Projections.Launch do
  @moduledoc """
  The one place the Elixir SDK starts programs, which records each start.

  The Elixir SDK starts programs through one recorded place, so a run lists what that code started:
  this module. The tool runner (`Projections.Request.run/4`) and the SDK's own Git start theirs
  through it, and it records each (`started/0`): the program as started, the purpose its code gave,
  the directory it ran in and how it ended. When the runner asks (it sets
  `PROJECTIONS_REPORT_STARTED=1`), the extractor reports the record beside its extraction or
  failure report as `started` (docs/contracts/extractor-started.md), which the runner adds to its
  own. The record is an audit trail of that code, not a guarantee: what those programs start, and
  what third-party libraries start internally, is invisible to it.

  Use it directly only for what `Projections.Request.run/4` can't run:

      {version, 0} = Projections.Launch.cmd("mix", ["--version"], purpose: "Reading Mix's version")
  """

  # The variable the runner sets, to `1`, when it reads `started` beside the extraction or failure report: without it,
  # an extractor reports nothing, as a runner that doesn't read the name would reject it.
  @report_started "PROJECTIONS_REPORT_STARTED"
  # The most starts one extraction reports: the latest, as a run's log keeps the latest.
  @max_started 100
  # The most characters of a start's program, purpose, directory or reason reported, so a report stays small.
  @max_field_characters 512
  # The process that holds the record, registered under this name and started when first needed.
  @holder __MODULE__

  @typedoc """
  A program the SDK started, as `started` carries it: `"program"` (as started: as resolved, when
  it was), `"purpose"` (absent when its code gave none), `"directory"` (the absolute directory it
  ran in) and `"outcome"`: `"running"` (not seen to end), `"exited"` with its `"exitCode"`,
  `"ended"` without one or `"not-started"`, each with a `"reason"`, or `"stopped"` by the code that
  started it.
  """
  @type start :: %{optional(String.t()) => String.t() | integer()}

  @doc "The variable the runner sets, to `1`, to read the programs an extractor started."
  @spec report_variable() :: String.t()
  def report_variable, do: @report_started

  @doc """
  Runs `program` with `arguments` as `System.cmd/3` does, recorded: its options are
  `System.cmd/3`'s, and `:purpose`, why its code starts it (said in the record; blank for none).
  A program that can't start is recorded as not started, with why, and raises as `System.cmd/3`
  raises.
  """
  @spec cmd(String.t(), [String.t()], keyword()) :: {Collectable.t(), non_neg_integer()}
  def cmd(program, arguments, options \\ []) do
    {purpose, options} = Keyword.pop(options, :purpose)
    resolved = resolved(program)
    id = record(resolved, purpose, options[:cd])

    try do
      {output, status} = System.cmd(resolved, arguments, options)
      set(id, "exited", status, nil)
      {output, status}
    rescue
      error in ErlangError ->
        set(id, "not-started", nil, Exception.message(error))
        reraise error, __STACKTRACE__
    end
  end

  @doc """
  Opens a port running `program` with `arguments`, as
  `Port.open({:spawn_executable, program}, [args: arguments] ++ settings)` does, recorded:
  `settings` are `Port.open/2`'s (`:exit_status` always among them), and `{:purpose, why}`. Say how
  it ended with `exited/2` when the port's `{port, {:exit_status, status}}` comes, or `stopped/1`
  when its code stops it. A program that can't start is recorded as not started, with why, and
  raises as `Port.open/2` raises.
  """
  @spec open(String.t(), [String.t()], list()) :: port()
  def open(program, arguments, settings \\ []) do
    resolved = resolved(program)
    open_as(resolved, resolved, arguments, settings)
  end

  @doc false
  # Opens a port running `executable` with `arguments`, recorded as a start of `program`: the tool a script of the
  # runner's own `exec`s, as `/bin/sh` runs it.
  @spec open_as(String.t(), String.t(), [String.t()], list()) :: port()
  def open_as(program, executable, arguments, settings) do
    {purpose, settings} =
      case List.keytake(settings, :purpose, 0) do
        {{:purpose, purpose}, rest} -> {purpose, rest}
        nil -> {nil, settings}
      end

    directory =
      case List.keyfind(settings, :cd, 0) do
        {:cd, directory} -> to_string(directory)
        nil -> nil
      end

    settings = if :exit_status in settings, do: settings, else: [:exit_status | settings]
    id = record(program, purpose, directory)

    try do
      port = Port.open({:spawn_executable, executable}, [{:args, arguments} | settings])
      Agent.update(holder(), fn state -> put_in(state, [:ports, port], id) end)
      port
    rescue
      error in ErlangError ->
        set(id, "not-started", nil, Exception.message(error))
        reraise error, __STACKTRACE__
    end
  end

  @doc "Says that the program `port` runs (`open/3`) exited with `status`."
  @spec exited(port(), integer()) :: :ok
  def exited(port, status) when is_integer(status), do: ended(port, "exited", status, nil)

  @doc "Says that the code that started `port`'s program (`open/3`) stopped it."
  @spec stopped(port()) :: :ok
  def stopped(port), do: ended(port, "stopped", nil, nil)

  @doc false
  # Says that `port`'s program never started, for `reason`: a script of the runner's own found it couldn't `exec` it.
  @spec not_started(port(), String.t()) :: :ok
  def not_started(port, reason), do: ended(port, "not-started", nil, reason)

  @doc false
  # Records that `program` couldn't start for `purpose` in `directory`, for `reason`: one the SDK found no program for.
  @spec not_started(String.t(), String.t() | nil, String.t() | nil, String.t()) :: :ok
  def not_started(program, purpose, directory, reason),
    do: program |> record(purpose, directory) |> set("not-started", nil, reason)

  @doc """
  The programs this process started, oldest first, as `started` carries them: at most 100, the
  latest.
  """
  @spec started() :: [start()]
  def started do
    holder()
    |> Agent.get(fn state -> state.starts end)
    |> Enum.map(fn {_id, start} ->
      start |> Enum.reject(fn {_field, value} -> value == nil end) |> Map.new()
    end)
  end

  @doc false
  # `document` (an extraction or a failure report) with `started` when the runner asks for it and there is any;
  # otherwise as it is, as a runner that doesn't ask would reject the name.
  @spec reported(map()) :: map()
  def reported(document) do
    with "1" <- System.get_env(@report_started),
         [_ | _] = started <- started() do
      Map.put(document, "started", started)
    else
      _ -> document
    end
  end

  # The program as started: a name found on `PATH` as the path it resolves to.
  defp resolved(program) do
    if Path.type(program) == :absolute or String.contains?(program, ["/", "\\"]),
      do: program,
      else: System.find_executable(program) || program
  end

  # Records a start of `program` for `purpose` in `directory` (this process's when nil, and relative to it when
  # relative), running until its end is said: its ID.
  defp record(program, purpose, directory) do
    start = %{
      "program" => cut(program),
      "purpose" => purpose |> said() |> cut(),
      "directory" => directory |> absolute() |> cut(),
      "outcome" => "running"
    }

    Agent.get_and_update(holder(), fn %{next: id, starts: starts} = state ->
      starts = Enum.take(starts ++ [{id, start}], -@max_started)
      {id, %{state | next: id + 1, starts: starts}}
    end)
  end

  # Says how the start `id` ended, while it is among those kept.
  defp set(id, outcome, exit_code, reason) do
    Agent.update(holder(), fn state ->
      starts =
        Enum.map(state.starts, fn
          {^id, start} ->
            {id,
             Map.merge(start, %{
               "outcome" => outcome,
               "exitCode" => exit_code,
               "reason" => cut(reason)
             })}

          kept ->
            kept
        end)

      %{state | starts: starts}
    end)
  end

  # Says how `port`'s program ended, once.
  defp ended(port, outcome, exit_code, reason) do
    id = Agent.get_and_update(holder(), fn state -> pop_in(state, [:ports, port]) end)
    if id, do: set(id, outcome, exit_code, reason)
    :ok
  end

  defp said(purpose) when is_binary(purpose) do
    case String.trim(purpose) do
      "" -> nil
      trimmed -> trimmed
    end
  end

  defp said(_purpose), do: nil

  defp absolute(directory) do
    cwd =
      case File.cwd() do
        {:ok, cwd} -> cwd
        {:error, _} -> "."
      end

    Path.expand(directory || cwd, cwd)
  end

  # `text` cut to `@max_field_characters` characters, with an ellipsis.
  defp cut(nil), do: nil

  defp cut(text) do
    characters = text |> to_string() |> String.replace_invalid() |> String.codepoints()

    if length(characters) <= @max_field_characters,
      do: Enum.join(characters),
      else: Enum.join(Enum.take(characters, @max_field_characters)) <> "\u2026"
  end

  # The process that holds the record, unlinked from whichever process first asked, so the record outlives it.
  defp holder do
    case Process.whereis(@holder) do
      nil ->
        case Agent.start(fn -> %{next: 0, starts: [], ports: %{}} end, name: @holder) do
          {:ok, pid} -> pid
          {:error, {:already_started, pid}} -> pid
        end

      pid ->
        pid
    end
  end
end
