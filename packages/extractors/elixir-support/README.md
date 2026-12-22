---
description: "Shared support for the Elixir extractors: a reader for Elixir source"
---

# Elixir support

`projections-extractor-elixir-support` is shared by
[`phoenix-routes`](../phoenix-routes/README.md) and
[`ecto-schema`](../ecto-schema/README.md); it registers no extractor itself. It
reads the Elixir that Phoenix routers, Ecto schema modules and migrations are
written in without running Elixir, so extraction needs no Elixir, Mix,
dependencies or database and works on any revision, however old its
dependencies.

```rust
let statements = projections_extractor_elixir_support::parse(source, "lib/shop_web/router.ex")?;
```

## The reader

`parse` turns source into expressions with Elixir's operator precedence: calls
with and without parentheses, local and remote (`Mix.env()`), with their
positional and keyword arguments and their `do`/`end` blocks (`else`, `rescue`,
`catch` and `after` sections included), which bind to the outermost call as in
Elixir; `do:` keywords become one-statement blocks. Literals are read as data:
atoms (quoted ones too), strings (escapes decoded, interpolation kept as text),
heredocs, charlists, sigils (`~w(a b)a` and heredoc sigils), numbers, lists,
keyword lists, tuples, maps and structs, aliases (`MyApp.Accounts.User`,
`__MODULE__`) and module attributes (`@primary_key {...}`). `fn` blocks, clauses
(`pattern -> body`), captures and the rest of Elixir's operators are read so
that they don't stop the reader.

It doesn't expand macros or evaluate anything. Each expression keeps its line
and source text, so each reader can quote what it didn't interpret rather than
guess. Only source that isn't valid Elixir (an unterminated string or heredoc, a
block never closed) is an error, a `SyntaxError` naming the file and line.

## Tests

```sh
cargo test -p projections-extractor-elixir-support
```
