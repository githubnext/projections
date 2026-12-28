defmodule Projections.Elixir.Anchor do
  @moduledoc """
  A path a definition's inputs name (a router, a directory of schemas), as the subject's anchor:
  its path in the project, written as the Rust SDK names it, so the Elixir built-ins find and name
  what they read as their Rust predecessors did. `.` and empty segments drop, a trailing `/` too,
  and each `..` climbs a directory. One that leaves the project (a `..` past its root, or an
  absolute path) isn't an anchor `Projections.Request.subject_exists?/2` can check.

      iex> Projections.Elixir.Anchor.in_project("./lib/./shop_web//router.ex")
      {:ok, "lib/shop_web/router.ex"}

      iex> Projections.Elixir.Anchor.in_project("../web/lib/web_web/router.ex")
      :outside
  """

  @doc "`path` as an anchor in the project, or `:outside` when it leaves the project."
  @spec in_project(String.t()) :: {:ok, String.t()} | :outside
  def in_project("/" <> _absolute), do: :outside

  def in_project(path) when is_binary(path) do
    path
    |> String.split("/")
    |> Enum.reduce_while([], fn
      part, parts when part in ["", "."] -> {:cont, parts}
      "..", [] -> {:halt, :outside}
      "..", [_ | parts] -> {:cont, parts}
      part, parts -> {:cont, [part | parts]}
    end)
    |> case do
      :outside -> :outside
      parts -> {:ok, parts |> Enum.reverse() |> Enum.join("/")}
    end
  end
end
