---
description: The Ruby extractor SDK, the githubnext-projections gem (Ruby 3.3, the standard library alone), its conformance driver and tests
---

# The Ruby extractor SDK

`githubnext-projections`, the extractor SDK for Ruby, is being built in slices
([#1787](https://github.com/githubnext/projections/issues/1787), the plan in
[extractor SDKs](../../../docs/design/proposals/extractor-sdks.md)), so that the
Rails built-ins can move to Ruby. It needs **Ruby 3.3 or later**, the oldest
Ruby still maintained upstream, and depends on Ruby's standard library alone. It
passes every tier of the
[conformance suite](../../../docs/contracts/extractors.md#conformance)
(`.sdks/ruby.yaml`; the cases Ruby rules out are declared in
[`gaps.json`](../../schemas/fixtures/sdk/gaps.json)). Every release attaches it
as a gem ([installing](#installing)). Why it is built this way is
[decision 0088](../../../.decisions/0088-ruby-sdk-standard-library-alone.md).

```ruby
require "githubnext/projections"

GitHubNext::Projections.run do |request|
  gemfiles = request.files.select { |path| File.basename(path) == "Gemfile" }
  {entities: gemfiles.map { |path| {id: "bundle:#{path}", kind: "bundle", label: path} }}
end
```

`Projections.run` reads the request on stdin, gives it to the block, the
extractor, and [publishes](../../../docs/contracts/extractor-result.md) the
extraction the block answers to the file the request names, so stdout is free
for any output (`Projections.log` writes diagnostics to stderr). An extraction
is a hash, its keys strings or symbols, or a `Schema::Extraction`: its entities
and relationships are arrays of items with an `id`, or hashes of them keyed by
ID, which the SDK checks and writes in the Engine's order, with the protocol's
fields filled in.

An error the extractor doesn't rescue is reported in the SDK's words alone: a
pull request or CI artifact shows which stage failed, how a tool `Request#run`
ran ended, or the error's class (`The extractor failed with KeyError`), and
where the whole error is, never its message, which can hold a tool's output or a
secret. **To share why, call `Projections.fail` with a reason in your own
words**, keeping tool output and secrets out of it:
`Projections.fail("No Gemfile.lock in the project: run bundle lock")`.
`Projections.run(summaries: :messages)` designates your errors' messages for
output instead: you are then responsible for none of them holding a tool's
output or a secret, and a tool's failure still says only the SDK's words. Either
way, a tool run with a `purpose:`, what the extractor was doing in your words,
leads the summary with it
(`Listing the routes failed: bin/rails exited with exit code 1`). A command
`Kernel#system` ran with `exception: true` is said by how it ended
(`A command exited with exit code 1`), never by its command line.

## Installing

Until rubygems.org publishing is approved, every release attaches the gem,
`githubnext-projections-<version>.gem`, with its `.sha256`. Use the version of
the Projections that runs your extractor (`projections --version`). With
Bundler, take it from the release's tag:

```ruby
gem "githubnext-projections", git: "https://github.com/githubnext/projections",
                              tag: "vVERSION", glob: "packages/extractors/sdk-ruby/*.gemspec"
```

or install the attached gem, `gem install ./githubnext-projections-VERSION.gem`.
It needs Ruby 3.3 or later, and nothing but what Ruby installs: its standard
library and Fiddle. The release proof installs the gem and runs an extractor and
an extension test on it before the release attaches it
([RubyGems publishing](../../../docs/maintainers/rubygems-publishing.md)).

## What's in it

- `GitHubNext::Projections`: the entry point (`run`, `fail`, `log`),
  `normalize`, which checks and orders an extraction as the runner reads it, and
  the contract's constants (`PROTOCOL_VERSION`, `MAX_WARNINGS`, …).
- `Request`: the request (`Request.read`, `Request.parse`), its accessors
  (`root`, `project`, `files`, `definition`, `inputs`, `trusted?`, …), the
  subject's anchors (`subject_exists?`, `subject_matches?`), warnings (`warn`,
  given a message, a hash or a `Diagnostic`), tools run from an argument list,
  never through a shell, with the runner's environment, trust checked and stdout
  bounded (`run`, raising a `ToolError`), files read inside the revision
  (`read_text`, `read_bytes`, `resolve_path`, `repository_path`, raising
  `ExtractorInputError` for a path it refuses), token estimates
  (`estimate_tokens`), and the extraction it finishes and writes, once
  (`finish`, `write`). A file is read only when it is one of the revision's own,
  within the declared scope, and never through a symbolic link or junction, even
  one swapped in after the path was checked: each directory is opened relative
  to the one before it (`openat` on Linux and macOS, `NtCreateFile` on Windows),
  through Fiddle, which Ruby ships, and the gem's one dependency. A commit the
  runner gives as Git objects, with nothing on disk (`repository.mode`
  `git-objects`), is listed from its tree and read with `git`, as the Rust SDK
  reads it: a symbolic link is listed but never read, a submodule isn't a file,
  and `root` and `resolve_path` say the request has no `repository.root`.
  `exists?(path)` tells whether a path is a file of the revision or a folder
  holding some, and `subject_found(anchor, exists)` records an anchor of the
  subject the extractor checked itself, as the Rust SDK's `Context::exists` and
  `Context::subject_found` do. `exists?` reads a path lexically: it may leave
  the project (`../shared` from a nested project) but never the repository, it
  follows no link (one at any component of the path raises
  `ExtractorInputError`), a path under a file (where a later revision has a
  folder) is absent, and a path outside the declared scope raises
  `ExtractorInputError` rather than being absent, unless a glob the definition
  declares holds it (`repository.declaredScope`, as the Rust SDK's
  `Context::subject_exists` reads it): it is then absent from a revision whose
  files lack it.
- `Pipeline` and `Stage`: named stages over a shared context, which a team
  composes with its own (`before`, `after`, `replace`, `without`); a stage's
  failure is a `StageFailedError`. `Context` holds a library's analysis and the
  `Graph` its stages draw items in, refusing a team's stage the namespaces the
  extractor reserves (`Graph#draw`); `Projections.stage_names` names the stages.
- Generated values (`Projections.basis`, `Projections.basis_digest`,
  `Generations.read(request).generate(path, basis) { … }`), canonical JSON
  (`Projections.canonical_json`) and token estimates
  (`Projections.estimate_tokens`, `TOKEN_ESTIMATORS`), each as every SDK
  computes them.
- `Schema`: the protocol's types (`Extraction`, `Entity`, `Relationship`,
  `Evidence`, the request's `Request`), records over JSON: each field has a
  reader and a writer in Ruby's case (`entity.previous_ids`,
  `entity.label = "A"`), and `to_h` is the record's JSON, members this SDK
  doesn't know included. A reader answers nil for a member that's absent, and a
  writer given nil removes it; an array of records is the record's own, so
  `extraction.entities << entity` adds to it.
- `Domains`: each domain schema's kinds, what their `data` holds, and a factory
  per kind
  (`Domains::Database.column(id, label, Domains::Database::ColumnData.new(type: "integer"))`).
- `Written`: an `api/v0` declaration's signature and written form, built a
  fragment at a time so they always agree
  (`Written.new.push("def", kind: "keyword")`; `signature` and `fragments`), and
  `Written.text`, the text of the fragments within one structure.
- `Json`: JSON as the protocol reads it, refusing an object with a member twice
  as the Engine does, and writes it.

`require "githubnext/projections/testing"` adds `Testing`: `compose` runs a
built-in and an extension of it, and fails (`Testing::PreservationError`) unless
the extension keeps the built-in's schema and every one of its items, draws a
well-formed extraction and draws the same one again, answering the IDs it adds;
`fixture_request` makes a request for a fixture directory, and `match_golden`
compares a value with a golden file (`PROJECTIONS_UPDATE_GOLDEN=1` writes it).
The whole API is in the
[Ruby extractor SDK reference](../../../docs/reference/ruby-extractor-sdk.md).

## The Ruby built-ins

The built-ins written in Ruby are here too: each one's program in [`cmd/`](cmd)
(`cmd/rails-schema/main.rb`, `cmd/rails-routes/main.rb`), and their library,
[`githubnext-projections-rails`](rails/README.md) (`rails/`), the core of
`rails-schema` and `rails-routes`, public so a team composes its own conventions
on top. Until they publish to RubyGems, the CLI bundles them with this SDK and
runs each program with the machine's Ruby
([0102](../../../.decisions/0102-built-ins-bundled-until-their-package-publishes.md)).

## Development

`ruby -S rake` checks that every file parses and the library loads without a
warning (`rake check`, the `ruby` gate of `npm run tools -- check`) and runs the
tests (`rake test`, or `npm run tools -- test packages/extractors/sdk-ruby`);
each also runs the same task of the Rails library beside it, with its own
`Rakefile`. The cases every SDK shares run through its conformance driver
(`conformance/`) with `npm run tools -- test sdk-conformance`; see
[conformance](../../../docs/contracts/extractors.md#conformance). Its constants,
shared messages, token weights, and protocol and domain types (`contract.rb`,
`token_weights.rb`, `schema.rb`, `domains/`) are generated from the SDK contract
and the schemas by `tools/sdkgen`.

The SDKs in every language share their concepts and names, differing only where
a language's idioms require it; a change to one is checked against the others in
[SDK consistency](../../../docs/contracts/extractors.md#sdk-consistency).
