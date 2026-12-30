---
description: "Shared support for the Ruby extractors: the runner of the Ruby built-ins' programs, a reader for declarative Ruby and ActiveSupport's inflections"
---

# Ruby support

`projections-extractor-ruby-support` registers no extractor itself. It runs the
Ruby built-ins' programs ([`program`](#programs):
[`rails-schema`](../rails-schema/README.md)'s), and reads the declarative Ruby
that Rails keeps its routes in without running Ruby, for
[`rails-routes`](../rails-routes/README.md), which so needs no Ruby, Bundler,
gems or database and works on any revision, however old its dependencies. Its
ActiveSupport inflections serve the Laravel built-ins' support too.

```rust
let statements = projections_extractor_ruby_support::parse(source, "config/routes.rb")?;
let mut inflections = projections_extractor_ruby_support::inflect::Inflections::default();
inflections.read(&parse(initializer, "config/initializers/inflections.rb")?);
```

## Programs

Interim, until the Ruby extractors publish to RubyGems
([0102](../../../.decisions/0102-built-ins-bundled-until-their-package-publishes.md)):
`program::run(cx, &program)` runs a built-in's Ruby program,
`packages/extractors/sdk-ruby/cmd/<id>/main.rb`, and answers its extraction. It
runs with the machine's Ruby 3.3 or newer (`ruby` on `PATH`, never one inside
the examined repository; anything else fails saying to install it), in a
directory of its own, with the Ruby SDK's `lib` and then the program's libraries
first on its load path, and isolated from the user's Ruby settings: `RUBYOPT`
and `RUBYLIB` are ignored, Bundler's and RubyGems' paths are left out of its
environment, and `did_you_mean`, `error_highlight` and `syntax_suggest` aren't
loaded. Its `PATH`, the SDK's `programs::confine` gives it, as every bridge's:
first the directory of the `git` the SDK reads a commit's Git objects with
(`git.exe` on Windows), never in a relative directory or inside the repository,
the checkout the run started in included, and named to the SDK by its path in
`PROJECTIONS_GIT`; without one, reading Git objects fails saying to install Git.
Then only `PATH`'s absolute directories outside the repository, which Ruby is
also asked its version with (as `projections doctor` asks it), so a version
manager's `ruby` finds its own tools and nothing the repository holds. The
machine's Ruby is the first `ruby` on the extractor's own `PATH` found as the
runner finds a program without `--trust`: only in absolute directories, never
in, or linking into, the repository, another checkout of it or the checkout the
run started in. The request is on its stdin, with the revision's files listed in
a file beside it; its warnings are the extraction's, its failure report the
extraction's failure, and its extraction is validated and its numbers read as a
Rust built-in writes them. The CLI embeds the SDK (`helpers/ruby-sdk`) and the
programs and their libraries (`helpers/ruby-extractors`); a source build reads
them from `packages/extractors/sdk-ruby`.

## The reader

`parse` turns source into statements: method calls with their receivers,
positional and keyword arguments (including hash rockets and `**`/`&` splats),
`do`/`end` and brace blocks with their parameters, and the literals
configuration DSLs use: strings (escapes decoded, interpolation kept as text),
symbols, numbers, regular expressions, `%w[]`/`%i[]`, `%q`/`%Q`/`%r`, heredocs
(`<<~`, `<<-`, quoted), arrays, hashes, constants and lambdas. `if`/`unless`
(with `elsif`/`else`) and modifier conditions are statements with their
condition's text.

It doesn't evaluate Ruby. Operators, assignments, method definitions, `case`,
loops and anything else it doesn't model are kept as text (`Kind::Other`,
`Stmt::Other`) with their line, so each reader can say what it didn't interpret
rather than guess. Only unbalanced source (an unterminated string or heredoc, a
block never closed, a stray `end`) is an error, a `SyntaxError` naming the file
and line.

## Inflections

`inflect::Inflections` singularizes and pluralizes as ActiveSupport does: its
default English rules, irregulars and uncountables (ported from
`activesupport/lib/active_support/inflections.rb`, MIT licensed; the notice is
in `src/inflect.rs`), applied newest first. `read` adds an application's own
`irregular`, `uncountable`, `plural` and `singular` rules from
`ActiveSupport::Inflector.inflections` blocks; `acronym` and `human` change
casing and display, not number, and are accepted. Any other rule is listed in
`unread`, for the extractor to report.

## Tests

```sh
cargo test -p projections-extractor-ruby-support
```
