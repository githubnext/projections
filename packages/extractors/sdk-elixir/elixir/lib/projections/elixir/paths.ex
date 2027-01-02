defmodule Projections.Elixir.Paths do
  @moduledoc """
  A path an extractor's inputs declare, relative to the project, as the Elixir built-ins read
  one: `.` segments, empty segments and a trailing `/` removed, and each `..` resolved against the
  segment before it, written with `/`. A declared path separates its folders with `/` alone, on
  every system, so one that holds a `\\` is an error (`:backslash`). A path that names the project
  itself is `"."`. One that leaves the project is an error, which a library reports as an invalid
  input before it checks the subject: one that starts with a `/`, holds a NUL, holds a `:` on
  Windows (a drive, or an alternate data stream), or has a `..` with nothing before it.

      iex> Projections.Elixir.Paths.normalize("./lib/../web/./lib/")
      {:ok, "web/lib"}

      iex> Projections.Elixir.Paths.normalize("../shared")
      {:error, :outside_project}
  """

  @doc """
  `path` normalized (`{:ok, normalized}`), `{:error, :backslash}` when it holds a `\\`, or
  `{:error, :outside_project}` when it leaves the project.
  """
  @spec normalize(String.t()) :: {:ok, String.t()} | {:error, :backslash | :outside_project}
  def normalize(path) when is_binary(path), do: normalize(path, match?({:win32, _}, :os.type()))

  @doc false
  # `normalize/1` with Windows' drives (`windows`) or every other system's.
  @spec normalize(String.t(), boolean()) ::
          {:ok, String.t()} | {:error, :backslash | :outside_project}
  def normalize(path, windows) when is_binary(path) do
    cond do
      String.contains?(path, "\\") ->
        {:error, :backslash}

      String.contains?(path, <<0>>) or String.starts_with?(path, "/") or
          (windows and String.contains?(path, ":")) ->
        {:error, :outside_project}

      true ->
        resolve(String.split(path, "/"))
    end
  end

  @doc """
  Why the declared path `path`, which `normalize/1` refuses for its `\\`, is refused, in the words
  every SDK says it in.
  """
  @spec backslash_refused(String.t()) :: String.t()
  def backslash_refused(path),
    do: "Use / to separate the folders of a declared path, not \\: #{path}"

  defp resolve(segments) do
    segments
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
