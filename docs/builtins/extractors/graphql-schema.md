# GraphQL schema

This extractor reads the GraphQL schema your committed SDL files define and
lists every type, field, argument, enum value and directive. When you compare
two revisions in a pull request, it answers one question: how does this change
the schema clients query, and does it break any of them?

<!-- generated: facts -->

- ID: `graphql-schema`
- Extraction schema: [`api/v0`](../../reference/schemas/api.md)
- Drawn by default with: [`api`](../renderers/api.md)
- Needs `--trust`: No (`none`)
- Default timeout: 30 seconds (`execution.timeoutMs` 30000)
- Suggested when the repository has: `**/*.graphql`, `**/*.graphqls`, `**/*.gql`

<!-- end generated: facts -->

## When to use it

Use this extractor in any repository that commits its GraphQL schema as SDL:
written by hand (schema-first), split across files that a server merges, or
printed from server code (code-first) and checked in. A raw diff of a printed
schema reorders and rewraps lines; this lists the fields and types that actually
changed, each as a signature, and marks the changes that break clients.

It reads only the files at each revision: no server, no code generator, no
network and no `--trust`, so it is quick on any commit in your history. It shows
what the files say, so a schema printed from code has to be printed and
committed for a code change to show up.

## What it reads

- **Files.** Every `.graphql`, `.graphqls` and `.gql` file, or those `paths`
  selects, as one schema. Files with only operations and fragments, such as a
  client's queries, are skipped, and so are the operations and fragments in a
  schema file. `projections explore` proposes the folders of the files that
  define part of a schema, skipping tests, fixtures and examples.
- **Extensions.** `extend type`, `extend enum`, `extend schema` and the rest
  fold into what they extend, wherever they are, so a schema split across files
  reads as one. A type that is only extended, as in a federated subgraph, is
  read from its extensions.
- **Types.** Each object, interface, union, enum, input and scalar type is a
  row, its signature its definition's first line
  (`type User implements Node & Entity`, `union SearchResult = User | Post`). It
  contains a row for each of its fields, input fields or enum values.
- **Fields.** A field's row reads as SDL writes it, its arguments in its
  signature: `posts(first: Int = 10, after: String): [Post!]!`.
- **Directives.** Each directive definition is a row. The directives applied to
  a declaration are its attributes: `deprecated` with its reason, and any other
  by its name with its arguments, such as `@key` `fields: "id"`.
- **The schema.** A `schema` row lists the root operation types, as a schema
  definition names them or else the types named `Query`, `Mutation` and
  `Subscription`.
- **Descriptions.** A changed description, a declaration's or one of its
  arguments', shows on its row, under the signature.

A file that doesn't parse fails the extraction, naming the file and line. A type
defined twice is read from its first definition, and the extraction's
diagnostics say so.

## Options

<!-- generated: inputs -->
<!-- prettier-ignore -->
| Input | Meaning |
|---|---|
| `exclude` | Array of globs to skip. |
| `paths` | Array of globs selecting the SDL files that make up the schema; default every .graphql, .graphqls and .gql file. Files with only operations or fragments are skipped. |

<!-- end generated: inputs -->

## Extending it with your conventions

The built-in is composable: it is composed from the public
[`graphql`](../../../packages/extractors/graphql/README.md) library. When your
schema follows a convention of its own, such as an `@internal` directive on the
fields you don't publish or an owner named in a type's description, write it as
a pass of your own and assemble it with the built-in's components in a small
typed program, run as a custom extractor, without forking the built-in. Each
declaration keeps the directives applied to it and its description, so the pass
reads your convention there. See
[Extending](../../../packages/extractors/graphql/README.md#extending).

## What a comparison shows

The [`api`](../renderers/api.md) renderer lists the schema's declarations, each
type followed by its members.

- **Added or removed** types, fields, input fields, enum values and directives.
- **Modified fields**: an argument added, removed or retyped, a default changed,
  the field's type changed, the field deprecated. Changed parts of the signature
  and attributes are struck through and underlined in place.
- **Modified types**: an interface implemented or no longer implemented, a union
  member added or removed, a change of kind (an object type that became an
  interface).

Its definition names the
[`api-compatibility`](../../../packages/comparators/api-compatibility/README.md)
comparator, whose GraphQL rules are graphql-js's `findBreakingChanges` and
`findDangerousChanges`, reproduced. Each change is classified:

- **Breaking**: a type, field, enum value, argument or directive removed; a
  required argument or required input field added; a non-null argument or input
  field that lost its default, so it is now required; a field's type changed in
  a way a client can't read (`String!` to `String`, `Int` to `Float`); an
  argument's or input field's type changed in a way a request can't give; a type
  that changed kind; an interface no longer implemented or a union member
  removed; a directive no longer repeatable or usable where it was; a root
  operation type removed or changed.
- **Additive**: anything new, including the changes graphql-js calls dangerous
  (an enum value or a union member added, which clients that handle every value
  may not handle).
- **Compatible**: a field made non-null, an argument made nullable, a
  declaration deprecated, a description changed.
- **Unknown**: any other changed default, which changes what requests that leave
  it out get, and changed applied directives, which are the server's to
  interpret.

The summary bar counts each level, and a **Breaking only** filter lists those
changes alone.

## Start from this definition

<!-- generated: definition -->

```json
{
  "comparator": "api-compatibility",
  "extractor": "graphql-schema",
  "id": "graphql-schema",
  "renderer": "api",
  "title": "GraphQL schema"
}
```

<!-- end generated: definition -->

## Limitations

- Only SDL is read: an introspection result (`schema.json`) isn't, and a schema
  built in code shows only once it is printed and committed.
- Built-in scalars and directives (`Int`, `String`, `@deprecated`, `@include`)
  aren't rows unless the files define them.
- Applied directives are attributes, and the comparator doesn't know what they
  mean: a changed `@auth` rule is classified as unknown.
- Federation's composition isn't run: a subgraph's schema is read as it is
  written, not as the supergraph composes it.
- The `api` renderer displays up to 500 declarations, though always every change
  with the declarations containing it; the host's table view shows all of them.

## Related

- [`api`](../renderers/api.md) — the renderer that lists the declarations.
- [`openapi-spec`](openapi-spec.md) — an HTTP API's operations and schemas, read
  from a committed OpenAPI or Swagger document.
- [The default comparator](../comparators/default.md) — determines what changed
  between revisions.

## How it works

See the [package README](../../../packages/extractors/graphql-schema/README.md)
for how the files are read, how declarations are identified and which contract
facts the comparator reads.

## Build your own

Consider writing a custom extractor if the committed files don't capture what
you need:

- **A schema that isn't committed**, built at run time by a code-first server.
  Print it with `--trust` in a command extractor, or commit it in CI.
- **A supergraph**, composed from several subgraphs before listing.
- **Breaking-change rules for your schema**, a comparator file classifying each
  change by your own compatibility policy.

**In VS Code**, open the Projections view, select **+ New Projection…**, choose
**Write a custom extractor, renderer or comparator** › **Custom extractor**, and
pick a language. You can also choose **Ask an agent to write it** and describe
what you want to see.

**With the CLI**:

```sh
projections init <id> --language node --renderer api
```

An extractor can be any program that prints an extraction. Test your changes as
you go with `projections show -p <id> --trust`.
[Write your first extractor](../../guides/first-extractor.md) walks through a
complete example, and the [`api/v0` schema](../../reference/schemas/api.md)
documents the fields the `api` renderer expects.
