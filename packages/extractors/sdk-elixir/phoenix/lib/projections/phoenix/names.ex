defmodule Projections.Phoenix.Names do
  @moduledoc """
  Names as Phoenix derives them: a resource's from its controller (`resource_name/2`), as
  `Phoenix.Naming.resource_name/2` does, and `underscore/1`, as `Macro.underscore/1` writes a name.
  """

  @doc """
  `MyAppWeb.UserController` to `user`, as `Phoenix.Naming.resource_name/2` names a resource: the
  module's last part without `suffix`, underscored.
  """
  @spec resource_name(String.t(), String.t()) :: String.t()
  def resource_name(module, suffix) do
    last = module |> String.split(".") |> List.last()
    last |> Projections.Phoenix.Syntax.strip_suffix(suffix) |> underscore()
  end

  @doc "`UserProfile` to `user_profile` and `HTTPClient` to `http_client`, as `Macro.underscore/1` writes them."
  @spec underscore(String.t()) :: String.t()
  def underscore(name) do
    chars = String.codepoints(name)

    chars
    |> Enum.with_index()
    |> Enum.reduce("", fn {c, index}, out ->
      if upper?(c) do
        previous = if index > 0, do: Enum.at(chars, index - 1)
        next = Enum.at(chars, index + 1)

        boundary =
          (previous != nil and (lower?(previous) or digit?(previous))) or
            (previous != nil and upper?(previous) and next != nil and lower?(next))

        out = if boundary and not String.ends_with?(out, "_"), do: out <> "_", else: out
        out <> String.downcase(c)
      else
        out <> c
      end
    end)
  end

  defp upper?(c), do: Regex.match?(~r/^\p{Lu}$/u, c)
  defp lower?(c), do: Regex.match?(~r/^\p{Ll}$/u, c)
  defp digit?(c), do: c in ~w(0 1 2 3 4 5 6 7 8 9)
end
