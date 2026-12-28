---
description: "rails-routes' goldens: a differential corpus of routes files and the output the Rust reader wrote for each"
---

# rails-routes' goldens

Each case in [`goldens.json`](goldens.json) is a repository (`repository`, a
directory here) and the definition's `inputs`. Its golden, in
[`goldens/`](goldens), is what `rails-routes` writes for it, byte for byte: the
extraction as `<name>.json`, or the failure as `<name>.txt`, and the
diagnostics it logs as `<name>.diagnostics.txt` when it logs any. A case with
`"dsl": "helpers"` is an extension's: the built-in's composition with its
evaluate stage made with a team's routing helpers (`api_version`,
`health_check`, `probes`, `versioned`, `restricted`, `legacy`, `feature` and
`twice`, without `direct`), one for each utility a helper uses.

The cases are a differential corpus: their goldens are the output of the Rust
reader that `rails-routes` was before it moved to Ruby, so the Ruby reader is
held to it. They cover:

- the fixtures the built-in started with (`storefront`, `api`), whose route
  tables ActionPack's own router printed ([`expected/`](expected),
  [`oracle.rb`](oracle.rb)), and the cases its Rust tests pinned (`monorepo`
  through `unread-inflection`, `gems-and-ruby` through `winning-staff`);
- realistic applications: a SaaS application with its routes split into
  `config/routes/` files, mounts, concerns, direct and resolve (`saas`), and a
  monorepo of a host application, its engines (`Billing::Engine.routes.draw`),
  an engine's dummy application and vendored, temporary and example
  applications (`engines*`);
- the routing DSL: every form of `resources` and `resource`, member,
  collection, new, nested and shallow routes (`resources`), the verbs, `match`
  and `via:`, `to:` as an action, a redirect or a Rack application, names,
  formats and requirements (`matching`), namespaces, scopes, `controller`,
  `defaults` and `constraints` blocks (`namespaces`), `with_options`, concerns,
  conditions and `draw` (`blocks`), and the shapes a routes file takes
  (`shapes`, `empty-draw`);
- Ruby's literal and statement syntax inside a draw block (`literals`), files
  that don't parse (`syntax-*`, `unclosed`), CRLF lines and a byte order mark
  (`crlf`, `bom`);
- `config.api_only` (`api-only`, `application-rb`), inflections
  (`inflection-rules`, `inflections-input*`), a team's routing helpers
  (`extend*`, `helpers*`) and invalid inputs (`input-*`).

## Where they came from

The goldens were written by the Rust reader: the `rails-routes` crate's
`tests/output.rs`, with the `rails-routing` library and `ruby-support`'s
reader, at commit `93f69200a`, by:

```sh
PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-rails-routes --test output
```

`inflections-unicode`, whose rules read `\w`, `\d` and `\b` by Unicode and
POSIX classes by ASCII as the Rust reader's regular expressions did, was written
the same way later, by the same reader at `ad790a341`.

The routes files are written by hand, as Rails applications write them.

## Changing them

The Rust reader is gone: the Ruby library's golden test
([`test/routes/golden_test.rb`](../../../sdk-ruby/rails/test/routes/golden_test.rb))
holds the library to every golden, byte for byte, the extension's cases with
the same helpers written in Ruby
([`test/routes/helpers.rb`](../../../sdk-ruby/rails/test/routes/helpers.rb)),
and this crate's `tests/output.rs` holds the built-in, the program run through
its bridge, to the built-in's, its items in ID order. A golden changes only when
the output should: the library's golden test writes them,

```sh
cd packages/extractors/sdk-ruby/rails
PROJECTIONS_UPDATE_GOLDEN=1 ruby -S rake test TESTOPTS=--name=/RoutesGoldenTest/
```

and every file it changed is read in review. A new case is an entry in
`goldens.json` and its repository here; its golden is then the Ruby reader's,
not a differential one.

These cases were left out of the corpus, as no port is held to them byte for
byte: a routes file that isn't UTF-8, which fails with each SDK's own words for
it; a routes file listed twice, which draws one application's IDs twice, which
no extraction may hold; and `to: lambda do … end`, whose `do` block Ruby gives
to the route's call, so the endpoint is `lambda` alone, where the Rust reader
gave it to `lambda`.
