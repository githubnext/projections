defmodule Projections.Subject do
  @moduledoc false
  # The extractor's subject: the anchors it checks (Projections.Request.subject_exists?/2, subject_matches?/2) and what
  # an extraction reports of them, `presence` and `missingInputs`, as every SDK reports them.

  alias Projections.{Anchors, Request, Words}

  @doc false
  # Projections.Request.subject_exists?/2.
  @spec exists?(Request.t(), String.t()) :: boolean()
  def exists?(request, path) do
    name = Anchors.anchor_name(path, false)
    project = Request.project(request)
    # An anchor may leave the project (`..`) but not the repository.
    target = Anchors.anchor_path(path, name, project)
    Anchors.require_in_scope!(path, name, project, Request.repository(request), false)

    exists =
      name == "" or target == "" or target == project or
        Enum.any?(
          Request.scoped_files(request),
          &(&1 == target or String.starts_with?(&1, target <> "/"))
        )

    anchor(request, name, exists)
  end

  @doc false
  # Projections.Request.subject_matches?/2 and /3.
  @spec matches?(Request.t(), String.t(), [String.t()] | nil) :: boolean()
  def matches?(request, pattern, files \\ nil) do
    project = Request.project(request)
    name = Anchors.glob_anchor(pattern, project)
    Anchors.require_in_scope!(pattern, name, project, Request.repository(request), true)
    expression = glob(name)

    anchor(
      request,
      name,
      Enum.any?(files || Request.files(request), &Regex.match?(expression, &1))
    )
  end

  @doc false
  # Projections.Request.subject_matches_any?/2: the alternatives normalized as matches?/2 normalizes them, those outside
  # the scope left out unless every one is (one that isn't a valid anchor is still an error), and those that match,
  # else every one, checked as anchors.
  @spec matches_any?(Request.t(), [String.t()]) :: boolean()
  def matches_any?(request, patterns) do
    alternatives =
      Enum.map(patterns, fn
        pattern when is_binary(pattern) ->
          pattern |> Anchors.strip_dot_slashes() |> String.trim_trailing("/")

        pattern ->
          pattern
      end)

    project = Request.project(request)

    reachable =
      Enum.filter(alternatives, fn pattern ->
        Anchors.outside_scope(
          pattern,
          Anchors.glob_anchor(pattern, project),
          project,
          Request.repository(request),
          true
        ) == nil
      end)

    alternatives = if reachable == [], do: alternatives, else: reachable
    files = Request.files(request)

    matching =
      Enum.filter(alternatives, fn pattern ->
        expression = glob(Anchors.glob_anchor(pattern, project))
        Enum.any?(files, &Regex.match?(expression, &1))
      end)

    Enum.each(if(matching == [], do: alternatives, else: matching), &matches?(request, &1))
    matching != []
  end

  # Records that the anchor `name` was checked, and whether it exists, in the request's state.
  defp anchor(%Request{state: state}, name, exists) do
    :ets.insert(state, {:subject_checked, true})

    if exists,
      do: :ets.insert(state, {:subject_found, true}),
      else: :ets.insert(state, {{:missing, name}, true})

    exists
  end

  @doc false
  # What the request's subject checks found: whether any was made, whether any anchor exists, and those that don't.
  @spec found(Request.t()) :: %{checked: boolean(), found: boolean(), missing: [String.t()]}
  def found(%Request{state: state}) do
    %{
      checked: :ets.member(state, :subject_checked),
      found: :ets.member(state, :subject_found),
      missing: state |> :ets.match({{:missing, :"$1"}, :_}) |> List.flatten() |> Enum.sort()
    }
  end

  @doc false
  # The Rust SDK's glob grammar for a subject anchor: `*` within a folder, `**` across folders, `**/` any folders, `?`
  # one character.
  @spec glob(String.t()) :: Regex.t()
  def glob(pattern), do: Regex.compile!("^" <> glob_source(pattern, []) <> "\\z", "u")

  defp glob_source("**/" <> rest, source), do: glob_source(rest, ["(?:.*/)?" | source])
  defp glob_source("**" <> rest, source), do: glob_source(rest, [".*" | source])
  defp glob_source("*" <> rest, source), do: glob_source(rest, ["[^/]*" | source])
  defp glob_source("?" <> rest, source), do: glob_source(rest, ["[^/]" | source])
  defp glob_source("", source), do: source |> Enum.reverse() |> IO.iodata_to_binary()

  defp glob_source(<<character::utf8, rest::binary>>, source),
    do: glob_source(rest, [Regex.escape(<<character::utf8>>) | source])

  @doc false
  # `document` (an extraction's JSON object) with what its subject checks found: the anchors it lacks are missing inputs
  # when the subject is absent (once one exists, those checked beside it aren't, unless the extractor reports it absent
  # itself), and its presence, unless given.
  @spec with_subject(map(), %{checked: boolean(), found: boolean(), missing: [String.t()]}) ::
          map()
  def with_subject(document, %{checked: checked, found: found, missing: missing}) do
    document =
      if missing != [] and (not found or document["presence"] == "absent") do
        given = document["missingInputs"]

        # A missingInputs that isn't a list of strings is left as given, for Projections to report.
        if given == nil or (is_list(given) and Enum.all?(given, &is_binary/1)) do
          Map.put(document, "missingInputs", Enum.sort(Enum.uniq((given || []) ++ missing)))
        else
          document
        end
      else
        document
      end

    if checked and not Map.has_key?(document, "presence") do
      if not found and (document["entities"] != [] or document["relationships"] != []) do
        raise ArgumentError,
              Words.say(:subject_absent_with_items,
                missing: missing |> Enum.sort() |> Enum.join(", ")
              )
      end

      Map.put(document, "presence", if(found, do: "present", else: "absent"))
    else
      document
    end
  end
end
