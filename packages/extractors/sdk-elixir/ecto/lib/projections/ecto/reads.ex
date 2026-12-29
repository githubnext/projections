defmodule Projections.Ecto.Reads do
  @moduledoc false
  # How the stages read the revision's Elixir sources and migrations: from the runner's copy with no links in it,
  # skipping what the copy leaves out.

  alias Projections.{Extractor, Request}

  @doc false
  # Whether `path`, one of the revision's files, is missing from the runner's copy with no links in it: a link, or a
  # file below one, which the copy leaves out and the runner names among the extraction's limitations. A file the copy
  # holds is read, and one that can't be read still fails.
  @spec left_out?(Request.t(), String.t()) :: boolean()
  def left_out?(request, path) do
    case Request.repository(request)["linkFree"] do
      %{"root" => root} when is_binary(root) ->
        relative = Request.repository_path(request, path)
        File.lstat(Path.join([root | String.split(relative, "/")])) == {:error, :enoent}

      _other ->
        false
    end
  end

  @doc false
  # The source at `path`, failing with what to do when it can't be read as one.
  @spec read!(Request.t(), String.t()) :: String.t()
  def read!(request, path) do
    Request.read_text!(request, path)
  rescue
    error in [Projections.ExtractorInputError] ->
      Extractor.fail(
        "An Elixir source can't be read: save it as UTF-8, at most 32 MiB, or leave it out with inputs.paths or inputs.migrations",
        %{message: Exception.message(error), path: path}
      )
  end
end
