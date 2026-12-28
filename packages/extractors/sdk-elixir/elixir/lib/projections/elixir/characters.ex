defmodule Projections.Elixir.Characters do
  @moduledoc false
  # The character classes the reader decides by, as Unicode defines them: a name's letters and digits, case, and
  # whitespace. ASCII is decided directly; other characters by their general category.

  # Unicode's White_Space characters outside ASCII.
  @wide_spaces [0x85, 0xA0, 0x1680, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000] ++
                 Enum.to_list(0x2000..0x200A)

  @doc false
  @spec whitespace?(integer() | nil) :: boolean()
  def whitespace?(c) when c in [?\s, ?\t, ?\n, ?\v, ?\f, ?\r], do: true
  def whitespace?(c) when c in @wide_spaces, do: true
  def whitespace?(_c), do: false

  @doc false
  @spec alphabetic?(integer() | nil) :: boolean()
  def alphabetic?(c) when c in ?a..?z or c in ?A..?Z, do: true
  def alphabetic?(c) when is_integer(c) and c < 0x80, do: false
  def alphabetic?(c) when is_integer(c), do: matches?(c, ~r/^[\p{L}\p{Nl}]$/u)
  def alphabetic?(_c), do: false

  @doc false
  @spec alphanumeric?(integer() | nil) :: boolean()
  def alphanumeric?(c) when c in ?0..?9, do: true
  def alphanumeric?(c) when is_integer(c) and c < 0x80, do: alphabetic?(c)
  def alphanumeric?(c) when is_integer(c), do: matches?(c, ~r/^[\p{L}\p{N}]$/u)
  def alphanumeric?(_c), do: false

  @doc false
  @spec uppercase?(integer() | nil) :: boolean()
  def uppercase?(c) when c in ?A..?Z, do: true
  def uppercase?(c) when is_integer(c) and c < 0x80, do: false
  def uppercase?(c) when is_integer(c), do: matches?(c, ~r/^\p{Lu}$/u)
  def uppercase?(_c), do: false

  @doc false
  @spec lowercase?(integer() | nil) :: boolean()
  def lowercase?(c) when c in ?a..?z, do: true
  def lowercase?(c) when is_integer(c) and c < 0x80, do: false
  def lowercase?(c) when is_integer(c), do: matches?(c, ~r/^\p{Ll}$/u)
  def lowercase?(_c), do: false

  @doc false
  @spec ascii_digit?(integer() | nil) :: boolean()
  def ascii_digit?(c), do: is_integer(c) and c in ?0..?9

  @doc false
  @spec ascii_hex_digit?(integer() | nil) :: boolean()
  def ascii_hex_digit?(c), do: is_integer(c) and (c in ?0..?9 or c in ?a..?f or c in ?A..?F)

  @doc false
  @spec ascii_alphabetic?(integer() | nil) :: boolean()
  def ascii_alphabetic?(c), do: is_integer(c) and (c in ?a..?z or c in ?A..?Z)

  @doc false
  @spec ascii_alphanumeric?(integer() | nil) :: boolean()
  def ascii_alphanumeric?(c), do: ascii_alphabetic?(c) or ascii_digit?(c)

  @doc false
  # `c` as a message quotes it: in single quotes, a control, format, separator or combining character as its code
  # point (`'\u{200b}'`).
  @spec quoted(integer()) :: String.t()
  def quoted(c) do
    inner =
      case c do
        ?\t -> "\\t"
        ?\r -> "\\r"
        ?\n -> "\\n"
        0 -> "\\0"
        ?' -> "\\'"
        ?\\ -> "\\\\"
        c when c < 0x20 or c == 0x7F -> escaped(c)
        c when c < 0x80 -> <<c>>
        c -> if matches?(c, ~r/^[\p{C}\p{Z}\p{Mn}\p{Me}]$/u), do: escaped(c), else: <<c::utf8>>
      end

    "'" <> inner <> "'"
  end

  defp escaped(c), do: "\\u{" <> String.downcase(Integer.to_string(c, 16)) <> "}"

  defp matches?(c, pattern) when c in 0xD800..0xDFFF or c > 0x10FFFF,
    do: Regex.match?(pattern, "")

  defp matches?(c, pattern), do: Regex.match?(pattern, <<c::utf8>>)
end
