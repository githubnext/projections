defmodule Projections.FailureWords do
  @moduledoc false
  # A failure's summary as messages of the extractor SDKs' English catalog
  # (.decisions/0119-producer-words-are-a-catalog-beside-it.md): each an ID of packages/extractors/sdk/messages/en.json
  # and its arguments, which every SDK emits alike for the same failure, beside the summary's English, which this SDK
  # writes as it always has: it formats no catalog (.decisions/0111-extractor-sdks-language-alone-and-idiomatic.md).
  # A message is `%{"id" => id, "args" => args}`, each argument text or a whole number (an exit code, a byte count),
  # never text a number is written in.

  alias Projections.{
    Contract,
    FailureSummary,
    ToolError,
    ToolFailedError,
    ToolNotStartedError,
    ToolOutputTooLargeError
  }

  @type message :: %{String.t() => String.t() | %{String.t() => String.t() | integer()}}

  # The most messages a failure's words have, as the schemas allow one `words` list (`maxWordsMessages`).
  @max_words 4
  # The setting of a run that bounds its stdout below the extraction's limit, as this SDK names it
  # (`Projections.Request.run/4`'s `max_stdout:`).
  @output_setting "max_stdout"
  # Each message whose summary also says the error's type, by the message without it.
  @with_type %{
    "sdk.extractor-failed" => "sdk.extractor-failed-with-type",
    "sdk.composition-stage-failed" => "sdk.composition-stage-failed-with-type"
  }

  @doc false
  # The message `id` with `args`.
  @spec message(String.t(), keyword() | map()) :: message()
  def message(id, args \\ []),
    do: %{"id" => id, "args" => Map.new(args, fn {name, arg} -> {to_string(name), arg} end)}

  @doc false
  # An extractor that ended with an error the SDK has no other words for.
  @spec extractor_failed() :: message()
  def extractor_failed, do: message("sdk.extractor-failed")

  @doc false
  # What the extractor was doing when a tool `Projections.Request.run/4` ran failed, in its author's words.
  @spec purpose_failed(String.t()) :: message()
  def purpose_failed(purpose), do: message("sdk.purpose-failed", purpose: purpose)

  @doc false
  # A stage of a pipeline that failed, its name quoted as the summary quotes it; nil for a name that isn't text.
  @spec stage_failed(term()) :: message() | nil
  def stage_failed(stage) when is_binary(stage),
    do: message("sdk.composition-stage-failed", stage: "`#{stage}`")

  def stage_failed(_stage), do: nil

  @doc false
  # `said`, which ends a summary, also saying the error's type `type` when there is one; nil when it can't.
  @spec with_type(message() | nil, String.t() | nil) :: message() | nil
  def with_type(said, nil), do: said
  def with_type(nil, _type), do: nil

  def with_type(%{"id" => id, "args" => args}, type) do
    case @with_type do
      %{^id => typed} -> message(typed, Map.put(args, "type", type))
      _ -> nil
    end
  end

  @doc false
  # What a failure's summary says of the failed tool `error` (`Projections.Tool.summary/1`), as the SDKs' message: nil
  # when what it holds isn't what the message takes, as one an extractor raised itself may hold.
  @spec of_tool(Exception.t()) :: message() | nil
  def of_tool(%{tool: tool}) when not is_binary(tool), do: nil

  def of_tool(%ToolNotStartedError{tool: tool}),
    do: message("sdk.tool-not-started", tool: tool)

  def of_tool(%ToolFailedError{tool: tool, exit_status: code}) when is_integer(code),
    do: message("sdk.tool-exited", tool: tool, code: code)

  def of_tool(%ToolOutputTooLargeError{} = error), do: too_large(error)
  def of_tool(%ToolError{tool: tool}), do: message("sdk.tool-failed", tool: tool)
  def of_tool(_error), do: nil

  # What a tool that wrote too much says: which limit it wrote past (`over`), and which setting raises it.
  defp too_large(%ToolOutputTooLargeError{tool: tool, written: nil}),
    do: too_large_message(tool, over: "most")

  defp too_large(%ToolOutputTooLargeError{written: written, limit: limit} = error)
       when is_integer(written) and is_integer(limit) do
    case error.extraction_limit do
      nil ->
        too_large_message(error.tool, over: "extraction", written: written, limit: limit)

      extraction when is_integer(extraction) ->
        over = if written <= extraction, do: "command", else: "command-and-extraction"

        too_large_message(error.tool,
          over: over,
          written: written,
          limit: limit,
          extraction: extraction
        )

      _ ->
        nil
    end
  end

  defp too_large(_error), do: nil

  defp too_large_message(tool, args) do
    message(
      "sdk.tool-output-too-large",
      [tool: tool, setting: @output_setting, most: Contract.max_stdout()] ++ args
    )
  end

  @doc false
  # `parts` as a failure's words for a summary whose whole text is `text`, each text argument as a summary says it
  # (`FailureSummary.summarized/1`): nil for no parts, more than @max_words, a part that has none (a summary partly in
  # other words has none), or a summary its bound cuts, which they'd say more than.
  @spec of([message() | nil], String.t()) :: [message()] | nil
  def of(parts, text) do
    if parts == [] or length(parts) > @max_words or nil in parts or not FailureSummary.fits?(text) do
      nil
    else
      Enum.map(parts, fn %{"args" => args} = part ->
        %{part | "args" => Map.new(args, fn {name, arg} -> {name, bounded(arg)} end)}
      end)
    end
  end

  defp bounded(arg) when is_binary(arg), do: FailureSummary.summarized(arg)
  defp bounded(arg), do: arg
end
