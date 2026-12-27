---
description: The Ruby extractor SDK, the githubnext-projections gem (Ruby 3.3, the standard library alone), its conformance driver and tests
---

# The Ruby extractor SDK

`githubnext-projections`, the extractor SDK for Ruby, is being built in slices
([#1787](https://github.com/githubnext/projections/issues/1787), the plan in
[extractor SDKs](../../../docs/design/proposals/extractor-sdks.md)), so that the
Rails built-ins can move to Ruby. It needs **Ruby 3.3 or later**, the oldest
Ruby still maintained upstream, and depends on Ruby's standard library alone. It
passes the `core` tier of the
[conformance suite](../../../docs/contracts/extractors.md#conformance)
(`.sdks/ruby.yaml`; the cases it doesn't run yet, and those Ruby rules out, are
declared in [`gaps.json`](../../schemas/fixtures/sdk/gaps.json)). It isn't
published yet. Why it is built this way is
[decision 0086](../../../.decisions/0086-ruby-sdk-standard-library-alone.md).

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

## What's in it

- `GitHubNext::Projections`: the entry point (`run`, `fail`, `log`),
  `normalize`, which checks and orders an extraction as the runner reads it, and
  the contract's constants (`PROTOCOL_VERSION`, `MAX_WARNINGS`, …).
- `Request`: the request (`Request.read`, `Request.parse`), its accessors
  (`root`, `project`, `files`, `definition`, `inputs`, `trusted?`, …), the
  subject's anchors (`subject_exists?`, `subject_matches?`), warnings (`warn`,
  given a message, a hash or a `Diagnostic`), tools run from an argument list,
  never through a shell, with the runner's environment, trust checked and stdout
  bounded (`run`, raising a `ToolError`), and the extraction it finishes and
  writes, once (`finish`, `write`).
- `Pipeline` and `Stage`: named stages over a shared context, which a team
  composes with its own (`before`, `after`, `replace`, `without`); a stage's
  failure is a `StageFailedError`.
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

The rest of the plan's tiers (paths and reads inside the revision, Git objects,
generated values, token estimates, composition and the extension harness) come
in the next slices.

## Development

`ruby -S rake` checks that every file parses and the library loads without a
warning (`rake check`, the `ruby` gate of `npm run tools -- check`) and runs the
tests (`rake test`, or `npm run tools -- test packages/extractors/sdk-ruby`).
The cases every SDK shares run through its conformance driver (`conformance/`)
with `npm run tools -- test sdk-conformance`; see
[conformance](../../../docs/contracts/extractors.md#conformance). Its constants,
shared messages, token weights, and protocol and domain types (`contract.rb`,
`token_weights.rb`, `schema.rb`, `domains/`) are generated from the SDK contract
and the schemas by `tools/sdkgen`.

The SDKs in every language share their concepts and names, differing only where
a language's idioms require it; a change to one is checked against the others in
[SDK consistency](../../../docs/contracts/extractors.md#sdk-consistency).
