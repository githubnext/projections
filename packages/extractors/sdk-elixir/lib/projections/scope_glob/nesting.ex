defmodule Projections.ScopeGlob.Nesting do
  @moduledoc false
  # How deep the runner's matcher nests a scope glob's regular expression (packages/extractors/sdk/src/runner_globs.rs),
  # for the parser. regex-syntax, its parser, counts a level for each group, alternation, sequence of more than one item,
  # repetition and bracketed class, and for a class's union of more than one member. What the matcher writes for a
  # token is `{items, nesting}`: how many items it adds to the sequence it's in, and how deep the deepest of them nests.

  # The deepest a glob's regular expression may nest: regex-syntax's limit, which globset's regex compiler keeps. A
  # sequence, class or star inside alternatives nests a level more, so a glob within the alternatives' limit can still
  # nest past it (`{a{a{…},b},b}` does at 84 groups).
  @max_nesting 250

  # What the runner's matcher writes for each token whose writing is fixed: `?` is `[^/]`, `*` is `[^/]*`, `**/` is
  # `(?:/?|.*/)`, `/**/` is `(?:/|/.*/)` and a trailing `/**` is `/` then `.*`.
  @fixed %{
    any: {1, 1},
    zero_or_more: {1, 2},
    recursive_prefix: {1, 4},
    recursive_zero_or_more: {1, 4},
    recursive_suffix: {2, 1}
  }

  @doc false
  # What the runner's matcher writes for alternatives of `branches`: nothing when no branch writes anything, else a
  # group, holding an alternation of those that do when more than one does.
  @spec alternates([[term()]]) :: {non_neg_integer(), non_neg_integer()}
  def alternates(branches) do
    case branches |> Enum.map(&sequence/1) |> Enum.reject(&is_nil/1) do
      [] -> {0, 0}
      [part] -> {1, part + 1}
      parts -> {1, Enum.max(parts) + 2}
    end
  end

  @doc false
  # Whether the runner's matcher's regular expression for `tokens`, the sequence `(?-u)^…$`, nests deeper than its
  # parser takes.
  @spec too_deep?([term()]) :: boolean()
  def too_deep?(tokens) do
    deepest =
      Enum.reduce(tokens, 0, fn token, deepest -> max(deepest, elem(written(token), 1)) end)

    1 + deepest > @max_nesting
  end

  # How deep `tokens` nest as the runner's matcher writes them in a sequence, a level more when that holds more than one
  # item, or nil when they write nothing.
  defp sequence(tokens) do
    {items, nesting} =
      Enum.reduce(tokens, {0, 0}, fn token, {items, nesting} ->
        {count, depth} = written(token)
        {items + count, max(nesting, depth)}
      end)

    case items do
      0 -> nil
      1 -> nesting
      _ -> nesting + 1
    end
  end

  # What the runner's matcher writes for `token`: a literal is its UTF-8 bytes; a class is bracketed, and a union of its
  # members' bytes when more than one (a range writes its start's bytes and its end's, the last of one and the first of
  # the other a range); and alternatives are what their parser noted as it closed them.
  defp written({:literal, character}), do: {byte_size(character), 0}

  defp written({:class, _negated, ranges}) do
    members =
      Enum.reduce(ranges, 0, fn
        {same, same}, sum -> sum + byte_size(same)
        {from, to}, sum -> sum + byte_size(from) + byte_size(to) - 1
      end)

    if members == 1, do: {1, 1}, else: {1, 2}
  end

  defp written({:alternates, _branches, written}), do: written
  defp written(kind), do: Map.fetch!(@fixed, kind)
end
