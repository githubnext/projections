defmodule Projections.ReadsTest do
  use ExUnit.Case, async: true

  alias Projections.{ExtractorInputError, JSON, Request}

  setup {Projections.Test.Requests, :tmp_dir}

  # A request for the revision in `root`, materialized, with `repository` over it.
  defp request(root, repository \\ %{}) do
    %{
      "protocolVersion" => 0,
      "projection" => %{"id" => "reads", "definition" => %{"id" => "reads"}},
      "repository" =>
        Map.merge(
          %{
            "mode" => "materialized",
            "root" => root,
            "revision" => %{
              "kind" => "commit",
              "ref" => "HEAD",
              "commit" => String.duplicate("0", 40),
              "dirty" => false
            }
          },
          repository
        ),
      "capabilities" => %{"trusted" => true, "network" => false}
    }
    |> JSON.encode!()
    |> IO.iodata_to_binary()
    |> Request.read!()
  end

  defp write(root, name, text) do
    path = Path.join(root, name)
    File.mkdir_p!(Path.dirname(path))
    File.write!(path, text)
  end

  test "reads the revision's files from the runner's copy with no links in it, within the scope",
       %{tmp_dir: root} do
    write(root, "app/lib/a.ex", "defmodule A, do: nil")
    write(root, "app/mix.exs", "")

    request =
      request(root, %{"project" => "app", "linkFree" => %{"root" => root}, "scope" => ["app/lib"]})

    assert Request.read_text!(request, "lib/a.ex") == "defmodule A, do: nil"

    assert {:error, %ExtractorInputError{message: message}} =
             Request.read_file(request, "mix.exs")

    assert message =~ "outside its declared scope (app/lib)"

    assert_raise ExtractorInputError, ~r/must stay within the repository/, fn ->
      Request.read_file!(request, "../../etc/passwd")
    end

    assert_raise ExtractorInputError, ~r/not a file of the examined revision/, fn ->
      Request.read_file!(request, "lib/gone.ex")
    end

    assert_raise ExtractorInputError, ~r/exceeds 3 bytes/, fn ->
      Request.read_file!(request, "lib/a.ex", max_bytes: 3)
    end
  end

  test "without the runner's copy, reads from disk are refused rather than risked", %{
    tmp_dir: root
  } do
    write(root, "a.txt", "a")

    assert_raise ExtractorInputError, ~r/extractor.linkFree/, fn ->
      Request.read_file!(request(root), "a.txt")
    end
  end

  @tag :unix
  test "a path that passes a symlink is refused before a tool runs in it", %{tmp_dir: root} do
    File.mkdir_p!(Path.join(root, "real"))
    File.ln_s!(Path.join(root, "real"), Path.join(root, "link"))
    request = request(root)
    assert Request.resolve_path(request, "real") == Path.join(root, "real")

    assert_raise ExtractorInputError, ~r/may not traverse symlinks/, fn ->
      Request.resolve_path(request, "link")
    end

    assert Request.resolve_path(request, "missing", allow_missing: true) ==
             Path.join(root, "missing")
  end

  test "a commit given as Git objects is listed from its tree and read from it", %{tmp_dir: root} do
    write(root, "src/a.txt", "from the tree")
    write(root, "big.txt", "0123456789")

    git = fn arguments ->
      {_, 0} =
        System.cmd("git", ["-c", "user.name=t", "-c", "user.email=t@t"] ++ arguments, cd: root)
    end

    git.(["init", "-q"])
    git.(["add", "-A"])
    {tree, 0} = System.cmd("git", ["write-tree"], cd: root)
    File.rm_rf!(Path.join(root, "src"))

    request =
      request(root, %{
        "mode" => "git-objects",
        "root" => nil,
        "git" => %{"directory" => Path.join(root, ".git"), "tree" => String.trim(tree)}
      })

    assert Request.files(request) == ["big.txt", "src/a.txt"]
    assert Request.read_text!(request, "src/a.txt") == "from the tree"

    assert_raise ExtractorInputError, ~r/exceeds 4 bytes/, fn ->
      Request.read_file!(request, "big.txt", max_bytes: 4)
    end

    # The batch stays in step after a blob it skipped.
    assert Request.read_text!(request, "src/a.txt") == "from the tree"

    assert_raise ExtractorInputError, ~r/Cannot open/, fn ->
      Request.read_file!(request, "gone.txt")
    end
  end
end
