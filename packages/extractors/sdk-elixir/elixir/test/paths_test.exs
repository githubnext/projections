defmodule Projections.Elixir.PathsTest do
  use ExUnit.Case, async: true

  alias Projections.Elixir.Paths

  doctest Paths

  test "normalizes `.` segments, empty segments, a trailing `/` and inner `..`" do
    assert Paths.normalize("./lib") == {:ok, "lib"}
    assert Paths.normalize("lib/./shop//accounts/") == {:ok, "lib/shop/accounts"}
    assert Paths.normalize("web/../lib/shop/..") == {:ok, "lib"}
    assert Paths.normalize(".") == {:ok, "."}
    assert Paths.normalize("./") == {:ok, "."}
    assert Paths.normalize("lib/..") == {:ok, "."}
  end

  test "a path that leaves the project is an error" do
    assert Paths.normalize("../shared") == {:error, :outside_project}
    assert Paths.normalize("lib/../../shared") == {:error, :outside_project}
    assert Paths.normalize("/lib") == {:error, :outside_project}
    assert Paths.normalize("lib/\0x") == {:error, :outside_project}
  end

  test "a `\\` is refused on every system" do
    for windows <- [true, false], path <- ["lib\\x\\y.ex", "..\\x", "C:\\x", "\\lib"] do
      assert Paths.normalize(path, windows) == {:error, :backslash}
    end

    assert Paths.backslash_refused("lib\\x") ==
             "Use / to separate the folders of a declared path, not \\: lib\\x"
  end

  test "on Windows a drive leaves the project; elsewhere `:` is a character of a name" do
    assert Paths.normalize("C:x", true) == {:error, :outside_project}
    assert Paths.normalize("/lib", true) == {:error, :outside_project}
    assert Paths.normalize("C:x", false) == {:ok, "C:x"}
  end
end
