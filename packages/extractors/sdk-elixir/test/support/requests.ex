defmodule Projections.Test.Requests do
  @moduledoc false
  # Requests the SDK's tests read: for a revision in `root`, trusted, with the definition's fields given.

  def request(root, definition \\ %{}) do
    Projections.Request.read!(
      Projections.JSON.encode!(%{
        "protocolVersion" => 0,
        "projection" => %{
          "id" => "test",
          "definition" => Map.merge(%{"id" => "test"}, definition)
        },
        "repository" => %{
          "mode" => "materialized",
          "root" => root,
          "revision" => %{
            "kind" => "commit",
            "ref" => "HEAD",
            "commit" => String.duplicate("0", 40),
            "dirty" => false
          }
        },
        "capabilities" => %{"trusted" => true, "network" => false}
      })
      |> IO.iodata_to_binary(),
      log: elem(StringIO.open(""), 1)
    )
  end
end
