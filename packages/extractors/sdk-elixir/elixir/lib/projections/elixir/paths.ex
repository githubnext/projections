defmodule Projections.Elixir.Paths do
  @moduledoc """
  A path an extractor's inputs declare, relative to the project, as the Elixir built-ins read
  one: `.` segments, empty segments and a trailing `/` removed, and each `..` resolved against
  the segment before it. A path that names the project itself is `"."`. One that leaves the
  project, by a `..` with nothing before it or by starting with `/`, is an error, which a library
  reports as an invalid input before it checks the subject.

      iex> Projections.Elixir.Paths.normalize("./lib/../web/./lib/")
      {:ok, "web/lib"}

      iex> Projections.Elixir.Paths.normalize("../shared")
      {:error, :outside_project}
  """

  @doc """
  `path` normalized (`{:ok, normalized}`), or `{:error, :outside_project}` when it leaves the
  project.
  """
  @spec normalize(String.t()) :: {:ok, String.t()} | {:error, :outside_project}
  def normalize("/" <> _absolute), do: {:error, :outside_project}

  def normalize(path) when is_binary(path) do
    path
    |> String.split("/")
    |> Enum.reduce_while([], fn
      segment, kept when segment in ["", "."] -> {:cont, kept}
      "..", [] -> {:halt, :outside_project}
      "..", [_segment | kept] -> {:cont, kept}
      segment, kept -> {:cont, [segment | kept]}
    end)
    |> case do
      :outside_project -> {:error, :outside_project}
      [] -> {:ok, "."}
      kept -> {:ok, kept |> Enum.reverse() |> Enum.join("/")}
    end
  end
end
