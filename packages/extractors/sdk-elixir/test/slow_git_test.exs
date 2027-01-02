defmodule Projections.SlowGitTest do
  # Not async: it puts a slow `git` ahead of the real one on PATH, which every reader in the VM would start.
  use ExUnit.Case, async: false

  alias Projections.{JSON, Request}

  setup {Projections.Test.Requests, :tmp_dir}

  # A git-objects request for the tree `tree` of the repository in `root`.
  defp request(root, tree) do
    %{
      "protocolVersion" => 0,
      "projection" => %{"id" => "reads", "definition" => %{"id" => "reads"}},
      "repository" => %{
        "mode" => "git-objects",
        "root" => nil,
        "revision" => %{
          "kind" => "commit",
          "ref" => "HEAD",
          "commit" => String.duplicate("0", 40),
          "dirty" => false
        },
        "git" => %{"directory" => Path.join(root, ".git"), "tree" => tree}
      },
      "capabilities" => %{"trusted" => true, "network" => false}
    }
    |> JSON.encode!()
    |> IO.iodata_to_binary()
    |> Request.read!()
  end

  @tag :unix
  test "a Git slower to start than the idle budget is waited for: the budget holds only a blob it stops writing",
       %{tmp_dir: root} do
    real = System.find_executable("git")
    File.mkdir_p!(Path.join(root, "src"))
    File.write!(Path.join(root, "src/a.txt"), "from the tree")

    git = fn arguments ->
      {_, 0} =
        System.cmd(real, ["-c", "user.name=t", "-c", "user.email=t@t"] ++ arguments, cd: root)
    end

    git.(["init", "-q"])
    git.(["add", "-A"])
    {tree, 0} = System.cmd(real, ["write-tree"], cd: root)

    # A git that takes 300 ms to start, first on PATH, under a 100 ms idle budget.
    slow = Path.join(root, "slow-git")
    File.mkdir_p!(slow)
    File.write!(Path.join(slow, "git"), "#!/bin/sh\nsleep 0.3\nexec '#{real}' \"$@\"\n")
    File.chmod!(Path.join(slow, "git"), 0o755)
    path = System.get_env("PATH")
    System.put_env("PATH", slow <> ":" <> path)
    Application.put_env(:githubnext_projections, :git_idle_milliseconds, 100)

    on_exit(fn ->
      System.put_env("PATH", path)
      Application.delete_env(:githubnext_projections, :git_idle_milliseconds)
    end)

    request = request(root, String.trim(tree))
    assert Request.read_text!(request, "src/a.txt") == "from the tree"
  end
end
