defmodule Projections.FailureSummary do
  @moduledoc false
  # A failure report's summary of an error the extractor didn't raise with Projections.Extractor.fail/2, in the SDK's
  # words alone (.decisions/0216-shared-summaries-hold-authored-words.md): which stages failed, outermost first, then
  # which tool and how, else that the extractor failed, with the exception's type. Never a message: one could repeat
  # what a tool was given or wrote, or a secret, and the summary is shared beyond the run's log, which keeps the whole
  # error. With `summaries: :messages`, the messages instead, a tool still said in the SDK's words. Either way, a failed
  # tool's purpose, the author's words, leads it, once.

  alias Projections.{FailureWords, StageFailedError, Tool, Words}

  # How many errors deep a summary follows an exception's `cause`: a cycle ends there.
  @max_causes 16
  # The longest type name a summary says.
  @max_type_chars 128
  # The most characters a summary keeps: a reason is one line someone reads.
  @max_summary_chars 1000
  # The marks besides white space that may separate a message's own words from its cause's message.
  @separators [":", ";", ",", "-"]

  @doc false
  @spec of(Exception.t() | {:throw | :exit, term()}, :sdk | :messages) :: String.t()
  def of(error, summaries), do: error |> with_words(summaries) |> elem(0)

  @doc false
  # The summary of `error` (`of/2`), and it as the SDKs' messages, shown in order (Projections.FailureWords): nil with
  # `summaries: :messages`, whose summaries are the extractor's own, and for a summary not all in the SDK's words or
  # cut to its bound.
  @spec with_words(Exception.t() | {:throw | :exit, term()}, :sdk | :messages) ::
          {String.t(), [FailureWords.message()] | nil}
  def with_words(error, summaries) do
    {text, tool, parts} = unpurposed(error, summaries == :messages)

    case tool && Tool.purpose(tool) do
      nil ->
        {summarized(text), parts && FailureWords.of(parts, text)}

      purpose ->
        purposed = "#{purpose} failed: #{text}"
        words = parts && FailureWords.of([FailureWords.purpose_failed(purpose) | parts], purposed)
        {summarized("#{purpose} failed: #{summarized(text)}"), words}
    end
  end

  # The summary without its tool's purpose, before its bound, the failed tool it names, if any, and its parts as the
  # SDKs' messages, each nil where it has none (all of them nil with `summaries: :messages`).
  defp unpurposed(error, messages?) do
    # A failed tool's whole message, which ends with what it wrote: no other message may share it.
    tool_message = if messages?, do: whole_tool_message(error), else: ""
    walk(error, messages?, tool_message, %{stages: [], staged: [], said: [], type: nil, seen: 0})
  end

  defp walk(at, messages?, tool_message, acc) when acc.seen < @max_causes and at != nil do
    acc = %{acc | seen: acc.seen + 1}

    cond do
      Tool.error?(at) ->
        words = if messages?, do: acc.said, else: acc.stages
        parts = if messages?, do: nil, else: acc.staged ++ [FailureWords.of_tool(at)]
        {Enum.join(words ++ [Tool.summary(at)], ": "), at, parts}

      match?(%StageFailedError{}, at) ->
        words = "The stage `#{at.stage}` failed"

        acc =
          if words in acc.stages,
            do: acc,
            else: %{
              acc
              | stages: acc.stages ++ [words],
                staged: acc.staged ++ [FailureWords.stage_failed(at.stage)],
                said: acc.said ++ [words]
            }

        walk(cause(at), messages?, tool_message, acc)

      true ->
        acc = %{acc | type: acc.type || type_of(at)}
        # A message is read only when it may be shared: an exception's message/1 can do anything.
        own = if messages?, do: own(at, tool_message), else: ""
        acc = if own == "" or own in acc.said, do: acc, else: %{acc | said: acc.said ++ [own]}
        walk(cause(at), messages?, tool_message, acc)
    end
  end

  defp walk(_at, true, _tool_message, %{said: said}) do
    shared = Enum.join(said, ": ")
    {if(shared == "", do: Words.say(:extractor_failed), else: shared), nil, nil}
  end

  defp walk(_at, false, _tool_message, %{stages: stages, staged: staged, type: type}) do
    {failed, stages} = List.pop_at(stages, -1, Words.say(:extractor_failed))
    {ended, staged} = List.pop_at(staged, -1, FailureWords.extractor_failed())
    last = if type, do: "#{failed} with #{type}", else: failed
    {Enum.join(stages ++ [last], ": "), nil, staged ++ [FailureWords.with_type(ended, type)]}
  end

  @doc false
  # What `error` was raised from: its `cause`, when that is an exception (or a stage's `{kind, value}`); else nil.
  @spec cause(term()) :: term()
  def cause(%StageFailedError{cause: {kind, _value} = cause}) when kind in [:throw, :exit],
    do: cause

  def cause(%{cause: cause}) when is_exception(cause), do: cause
  def cause(_error), do: nil

  # The type an error is (`RuntimeError`), as a summary may say it: a name, never text.
  defp type_of({kind, _value}) when kind in [:throw, :exit], do: Atom.to_string(kind)

  defp type_of(%module{}) do
    name = inspect(module)
    if byte_size(name) <= @max_type_chars and name =~ ~r/^[A-Za-z0-9_.]+$/, do: name
  end

  defp type_of(_error), do: nil

  # The whole message of the first tool error in `error`'s causes, trimmed; "" when none.
  defp whole_tool_message(error) do
    error
    |> Stream.unfold(fn
      nil -> nil
      at -> {at, cause(at)}
    end)
    |> Stream.take(@max_causes)
    |> Enum.find_value("", fn at -> if Tool.error?(at), do: String.trim(message_of(at)) end)
  end

  # What `error`'s message says of its own: without its cause's message, or a failed tool's whole one.
  defp own(error, tool_message),
    do: error |> message_of() |> String.trim() |> own_words(cause(error)) |> without(tool_message)

  # `message` without `cause`'s message when it ends with it whole, after nothing or a separator (white space, `:`,
  # `;`, `,` or `-`): the chain says it next. What's left loses its trailing separators. Words that only end as the
  # cause's message does are the author's own.
  defp own_words(message, nil), do: message

  defp own_words(message, cause) do
    said = cause |> message_of() |> String.trim()

    if said == "" or not String.ends_with?(message, said) do
      message
    else
      before = binary_part(message, 0, byte_size(message) - byte_size(said))

      if before == "" or separator?(String.last(before)),
        do: trim_separators(before, []),
        else: message
    end
  end

  # `message` without `whole`, a failed tool's whole message: cut back to where it starts, at the message's start or
  # after `: ` or `(`, wherever it does, then without trailing separators. A message that quotes only part of what the
  # tool wrote is the author's own text.
  defp without(message, ""), do: message

  defp without(message, whole) do
    :binary.matches(message, whole)
    |> Enum.find_value(message, fn {at, _length} ->
      before = binary_part(message, 0, at)

      if before == "" or String.ends_with?(before, [": ", "("]) do
        trim_separators(before, ["("])
      end
    end)
  end

  defp trim_separators(text, more) do
    case String.last(text) do
      nil ->
        ""

      last ->
        if separator?(last) or last in more,
          do: trim_separators(String.slice(text, 0..-2//1), more),
          else: text
    end
  end

  defp separator?(character), do: character in @separators or String.trim(character) == ""

  @doc false
  # `error`'s message; "" when it has none or reading it raises, so the failure is still reported.
  @spec message_of(term()) :: String.t()
  def message_of({kind, value}) when kind in [:throw, :exit] do
    Exception.format_banner(kind, value)
  rescue
    _ -> ""
  catch
    _, _ -> ""
  end

  def message_of(error) do
    Exception.message(error)
  rescue
    _ -> ""
  catch
    _, _ -> ""
  end

  @doc false
  # Whether `text` is a summary its bound keeps whole.
  @spec fits?(String.t()) :: boolean()
  def fits?(text),
    do: length(String.codepoints(String.replace_invalid(text))) <= @max_summary_chars

  @doc false
  # `text` as a summary says it: valid UTF-8, and at most @max_summary_chars characters, else at most that many of them
  # followed by an ellipsis. A cut inside a word keeps none of that word: a URL cut before its `@host` would keep
  # credentials no redaction can recognize.
  @spec summarized(String.t()) :: String.t()
  def summarized(text) do
    text = String.replace_invalid(text)
    characters = String.codepoints(text)

    if length(characters) <= @max_summary_chars do
      text
    else
      kept =
        characters
        |> Enum.take(@max_summary_chars + 1)
        |> Enum.reverse()
        |> Enum.drop_while(&(String.trim(&1) != ""))
        |> Enum.reverse()
        |> Enum.join()
        |> String.trim_trailing()

      kept <> "\u2026"
    end
  end
end
