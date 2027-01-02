defmodule Projections.Anchors do
  @moduledoc false
  # The anchors of an extraction's subject as Projections.Subject checks them: what each names, read by its text from the
  # project (it may leave the project, never the repository), and whether it is within a declared scope.

  alias Projections.{Paths, ScopeGlob, Words}

  @doc false
  # The anchor `anchor` names, without a leading `./` or a trailing `/`; "" for the project itself, which only a path
  # anchor may name. One that holds a `\` is refused, as every declared path is (`Projections.Paths.declared!/1`), and
  # so is one that starts at a root; its `..` steps may leave the project, never the repository (`anchor_path/3`).
  @spec anchor_name(term(), boolean()) :: String.t()
  def anchor_name(anchor, glob?) do
    invalid = fn ->
      raise ArgumentError, Words.say(:anchor_invalid, anchor: Words.quoted(anchor))
    end

    unless is_binary(anchor), do: invalid.()
    Paths.declared!(anchor)
    if String.trim(anchor) == "", do: invalid.()
    if String.starts_with?(anchor, "/"), do: raise(ArgumentError, outside_project(anchor))

    name = anchor |> strip_dot_slashes() |> String.trim_trailing("/")

    cond do
      name not in ["", "."] -> name
      glob? -> invalid.()
      true -> ""
    end
  end

  @doc false
  # `name` without its leading `./`s.
  @spec strip_dot_slashes(String.t()) :: String.t()
  def strip_dot_slashes("./" <> rest), do: strip_dot_slashes(rest)
  def strip_dot_slashes(name), do: name

  defp outside_project(anchor),
    do: Words.say(:anchor_outside_project, anchor: Words.quoted(anchor))

  @doc false
  # The glob anchor `pattern` as the extraction names it (`anchor_name/2`), with its `.` and `..` steps resolved by their
  # text (`Projections.Paths.glob_pattern/1`): an error when it climbs above the repository of the project `project`, or
  # resolves to nothing. It is checked as written first, so a step a `..` drops (`bad\0/../*.ex`) can't hide a `\` or
  # a NUL.
  @spec glob_anchor(term(), String.t()) :: String.t()
  def glob_anchor(pattern, project) do
    name = anchor_name(pattern, true)

    if String.contains?(pattern, <<0>>),
      do: raise(ArgumentError, Words.say(:anchor_invalid, anchor: Words.quoted(pattern)))

    if Paths.dot_steps?(pattern) do
      resolved = Paths.glob_pattern(pattern)
      anchor_path(pattern, resolved, project)

      if resolved == "",
        do: raise(ArgumentError, Words.say(:anchor_invalid, anchor: Words.quoted(pattern)))

      resolved
    else
      name
    end
  end

  @doc false
  # The anchor `name`, as `anchor` gave it, as a repository-relative path from the project `project`, read by its text:
  # `.` steps drop and each `..` climbs one folder, out of the project if it must; one that climbs above the repository,
  # is rooted once its leading `./` is dropped (`.//a`), or holds a NUL, is an error. So, on Windows, is one whose `..`
  # drops a step with a `:` (`C:/../a`): a drive or a stream, which resolving it would hide.
  @spec anchor_path(String.t(), String.t(), String.t()) :: String.t()
  def anchor_path(anchor, name, project) do
    if String.starts_with?(name, "/") or String.contains?(name, <<0>>),
      do: raise(ArgumentError, outside_project(anchor))

    windows = match?({:win32, _}, :os.type())

    (project <> "/" <> name)
    |> String.split("/")
    |> Enum.reduce([], fn
      step, steps when step in ["", "."] ->
        steps

      "..", [last | steps] ->
        if windows and String.contains?(last, ":"),
          do: raise(ArgumentError, outside_project(anchor)),
          else: steps

      "..", [] ->
        raise ArgumentError, outside_project(anchor)

      step, steps ->
        [step | steps]
    end)
    |> Enum.reverse()
    |> Enum.join("/")
  end

  @doc false
  # Why the anchor `name`, as `anchor` gave it, is outside a declared scope, or nil when it isn't. It is in the scope
  # when `scope` or `declaredScope` holds it, the latter matched as the runner matches its globs, so an anchor a glob
  # declares is absent at a revision that lacks it. A pattern with a wildcard is matched within the listed scope
  # instead: the scope can't tell a pattern whose files the revision lacks from one outside it.
  @spec outside_scope(String.t(), String.t(), String.t(), map(), boolean()) :: String.t() | nil
  def outside_scope(anchor, name, project, repository, glob?) do
    scope = repository["scope"]

    cond do
      name == "" or not is_list(scope) or (glob? and String.contains?(name, ["*", "?"])) ->
        nil

      true ->
        path = anchor_path(anchor, name, project)
        declared = repository["declaredScope"]

        cond do
          Enum.any?(scope, &(path == &1 or String.starts_with?(path, &1 <> "/"))) ->
            nil

          is_list(declared) and ScopeGlob.within_declared?(declared, path) ->
            nil

          true ->
            Words.say(:anchor_outside_scope,
              anchor: Words.quoted(path),
              scope: Enum.join(declared || scope, ", ")
            )
        end
    end
  end

  @doc false
  # An anchor outside a declared scope is an error, not absence: the revision's files there aren't listed.
  @spec require_in_scope!(String.t(), String.t(), String.t(), map(), boolean()) :: :ok
  def require_in_scope!(anchor, name, project, repository, glob?) do
    case outside_scope(anchor, name, project, repository, glob?) do
      nil -> :ok
      outside -> raise ArgumentError, outside
    end
  end
end
