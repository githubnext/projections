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
  end
end
