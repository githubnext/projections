defmodule Projections.RevisionFiles do
  @moduledoc false
  # The examined revision's own files, repository-relative and `/`-separated: those the runner listed
  # (`repository.files`), else a walk of a materialized copy, else what Git lists in a checkout. A commit given as Git
  # objects is listed by Projections.GitObjects.

  alias Projections.Words

  @doc false
  # The revision's own files, repository-relative, with the build outputs the definition declares: what
  # Projections.Request.files/1 lists, before it narrows them to the project and the scope. Listed from the repository's
  # root, so a revision from before a nested project existed has no files in it.
  @spec of(Projections.Request.t()) :: [String.t()]
  def of(request) do
    repository = Projections.Request.repository(request)
    outputs = repository["buildOutputs"]
    listing = get_in(repository, ["files", "file"])

    names =
      if repository["mode"] == "git-objects" and not (is_binary(listing) and listing != ""),
        do: Projections.GitObjects.files(Projections.GitObjects.of(request)),
        else: names(repository)

    names ++ if(is_list(outputs), do: outputs, else: [])
  end

  @doc false
  # Those of `names` within the declared scope `scope` (`repository.scope`, nil when none is declared): each is a path
  # of it, or under one.
  @spec in_scope([String.t()], [String.t()] | nil) :: [String.t()]
  def in_scope(names, scope) when is_list(scope) do
    scope = MapSet.new(scope)

    Enum.filter(names, fn path ->
      MapSet.member?(scope, path) or
        Enum.any?(:binary.matches(path, "/"), fn {index, _} ->
          MapSet.member?(scope, binary_part(path, 0, index))
        end)
    end)
  end

  def in_scope(names, _scope), do: names

  @doc false
  @spec names(map()) :: [String.t()]
  def names(repository) do
    listing = get_in(repository, ["files", "file"])

    cond do
      is_binary(listing) and listing != "" -> listed_before(listing)
      repository["mode"] == "materialized" -> walk(root!(repository), "")
      true -> listed(root!(repository))
    end
  end

  defp root!(repository) do
    case repository["root"] do
      root when is_binary(root) and root != "" -> root
      _ -> raise Projections.RequestError, Words.say(:no_root)
    end
  end

  # The revision's own files the runner listed in `file` (`repository.files.file`): a JSON array of paths.
  defp listed_before(file) do
    names = file |> File.read!() |> Projections.JSON.decode!()

    if is_list(names) and Enum.all?(names, &is_binary/1) do
      names
    else
      raise Projections.RequestError, Words.say(:file_list_not_paths, file: file)
    end
  end

  # Files and symlinks under `directory`, `/`-separated and relative to it, without following symlinked directories.
  defp walk(directory, prefix) do
    directory
    |> File.ls!()
    |> Enum.flat_map(fn entry ->
      path = Path.join(directory, entry)

      case File.lstat(path) do
        {:ok, %File.Stat{type: :directory}} -> walk(path, prefix <> entry <> "/")
        {:ok, %File.Stat{type: type}} when type in [:regular, :symlink] -> [prefix <> entry]
        _ -> []
      end
    end)
  end

  # What Git lists in the checkout `directory`, relative to it: tracked files and untracked ones it doesn't ignore. A
  # tracked file deleted from the working tree is listed too, and a nested repository as `name/`: neither is a file.
  defp listed(directory) do
    directory
    |> git(
      [
        "-c",
        "core.fsmonitor=false",
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard"
      ],
      []
    )
    |> String.split(<<0>>, trim: true)
    |> Enum.filter(fn name ->
      not String.ends_with?(name, "/") and
        match?(
          {:ok, %File.Stat{type: type}} when type in [:regular, :symlink],
          File.lstat(Path.join(directory, name))
        )
    end)
  end

  defp git(directory, arguments, environment) do
    case System.cmd("git", arguments, cd: directory, env: environment, stderr_to_stdout: false) do
      {output, 0} ->
        output

      {_output, status} ->
        raise "git #{Enum.join(arguments, " ")} exited with exit code #{status}"
    end
  end
end
