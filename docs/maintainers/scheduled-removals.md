# Scheduled removals

Everything deprecated that still ships is listed in
[`.deprecations.yaml`](../../.deprecations.yaml), with the release it must be
gone by. That file is the schedule a release checks: a release can't be cut
while an entry is due by it, and every deprecation marker in code names its
entry. Each removal also has its tracking issue, as
[0048](../../.decisions/0048-deprecation-optional-before-1-0.md) requires, which
the entry names in `issue`.

## Adding an entry

The pull request that deprecates something adds its entry, and the one that
removes it deletes the entry. An entry looks like this:

```yaml
- id: old-name
  kind: api
  what: The kit's `OldName` type.
  replacement: '`NewName`, the same type.'
  deprecated: 0.16.0
  remove: 0.17.0
  issue: 1234
  locations:
    - packages/renderers/kit/src/old-name.ts
    - {path: packages/renderers/kit/src/index.ts, contains: OldName}
```

- `id` is a stable name, in kebab case, that markers in code name.
- `kind` says what sort of thing it is: `api` (a function, type, option or
  export), `flag` (a command-line flag or argument, or a CLI endpoint's query
  parameter), `setting` (a configuration key or input), `value` (a value
  Projections writes or emits, such as a status or a name in its output),
  `schema` (a field or value a new version of a JSON Schema leaves out),
  `protocol` (a message or field between a host and what it embeds or runs),
  `layout` (a file layout or format read from a repository) or `built-in`.
- `what` and `replacement` say what is deprecated and what replaces it, as its
  users know them.
- `deprecated` is the release that first ships it deprecated, and `remove` the
  release it must be gone by: usually the next minor.
- `locations` are where it lives, which its removal deletes or edits: paths or
  globs (`*` within a segment, `**` across them) that must match a file or
  directory, or `{path: …, contains: …}` for text a file there must contain,
  such as the deprecated name.
- `issue` is the removal's tracking issue.
- `note` and `decision` are optional: why its removal waits for that release or
  what it takes, and the decision record behind it.

Quote a value with characters YAML reads specially (`: `, `?`, `|`, `(`, or a
leading backtick or quote), as in `{path: …, contains: 'tokens?'}`. The file's
schema is
[`packages/schemas/internal/deprecations.json`](../../packages/schemas/internal/deprecations.json),
generated from `packages/schemas/src/repository/tooling.ts`, so editors complete
and check it.

## Markers in code

Every deprecation marker in `packages/` names its entry in its text, as
`(deprecations: <id>)`:

```ts
/** @deprecated Use `NewName` (deprecations: old-name). */
```

```rust
#[deprecated(since = "0.16.0", note = "use `NewName` (deprecations: old-name)")]
```

The check reads TypeScript and JavaScript `@deprecated` tags, Rust
`#[deprecated]`, C# `[Obsolete]`, Java, Kotlin and PHP doc comments'
`@deprecated` tags, Kotlin's `@Deprecated(…)`, PHP's `#[\Deprecated]`, Go
`// Deprecated:` paragraphs, Swift `@available(…, deprecated…)`, Python
`@deprecated(…)` and `warnings.warn(…, DeprecationWarning)`, and Elixir
`@deprecated`, each where a line starts with it. Tests, fixtures and vendored
code are skipped. Ruby has no standard marker, so a Ruby deprecation is found by
its locations alone, as a flag, a setting or an emitted value is.

## The check

The `deprecations` gate of `tools check` (`npm run check:deprecations`) keeps
the file honest between releases. It fails when:

- the file is missing, or doesn't match its schema (when nothing is scheduled,
  it says `deprecations: []`);
- an entry repeats an ID, or its `remove` isn't later than its `deprecated`;
- a location no longer matches: the thing moved, so update the entry, or it's
  gone, so delete the entry;
- a deprecation marker names no entry, or one the file doesn't list.

## At release time

`npm run tools -- version <version>` refuses to bump while an entry's `remove`
is that release or an earlier one, its prereleases included (`0.16.0-beta.1`
counts as `0.16.0`), naming each entry and changing nothing. A missing or
unreadable file stops it too. The version check (`npm run tools -- version`, and
with `--tag` in the release workflow) fails a version set by hand the same way
([releasing](releasing.md)). So before cutting a release, remove what is due,
or, when something can't go yet, move its `remove` to a later release in a pull
request that says why in its `note`.

A field a published v0 schema marks `deprecated` is also in
[`removed-in-v1.json`](releasing.md#a-major-release), which 1.0.0 must empty
([0093](../../.decisions/0093-schema-field-replaced-in-three-steps.md)).
