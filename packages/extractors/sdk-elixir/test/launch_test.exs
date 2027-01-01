defmodule Projections.LaunchTest do
  use ExUnit.Case, async: false

  alias Projections.Launch

  test "a launch is recorded with how it ended" do
    git = System.find_executable("git")

    if git do
      {_version, 0} = Launch.cmd("git", ["--version"], purpose: " Checking Git ")

      assert %{
               "program" => ^git,
               "purpose" => "Checking Git",
               "outcome" => "exited",
               "exitCode" => 0
             } =
               List.last(Launch.started())
    end

    assert_raise ErlangError, fn -> Launch.cmd("definitely-not-a-program", []) end
    last = List.last(Launch.started())
    assert %{"program" => "definitely-not-a-program", "outcome" => "not-started"} = last
    assert last["reason"] != "" and not Map.has_key?(last, "purpose")
    assert last["directory"] == File.cwd!()
  end

  test "the record is reported only when the runner asks" do
    Launch.not_started("missing", nil, nil, "Not found")
    previous = System.get_env(Launch.report_variable())

    try do
      System.delete_env(Launch.report_variable())
      assert Launch.reported(%{"protocolVersion" => 0}) == %{"protocolVersion" => 0}

      System.put_env(Launch.report_variable(), "1")
      %{"started" => started} = Launch.reported(%{"protocolVersion" => 0})
      assert %{"program" => "missing", "outcome" => "not-started"} = List.last(started)
    after
      if previous,
        do: System.put_env(Launch.report_variable(), previous),
        else: System.delete_env(Launch.report_variable())
    end
  end
end
