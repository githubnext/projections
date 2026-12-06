defmodule HarborWeb.MixProject do
  use Mix.Project

  def project do
    [
      app: :harbor_web,
      version: "0.1.0",
      build_path: "../../_build",
      config_path: "../../config/config.exs",
      deps_path: "../../deps",
      lockfile: "../../mix.lock",
      elixir: "~> 1.14",
      deps: deps()
    ]
  end

  defp deps do
    [
      {:phoenix, "~> 1.7.14"},
      {:harbor, in_umbrella: true},
      {:jason, "~> 1.2"}
    ]
  end
end
