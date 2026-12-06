# OpenAPI

This extractor reads a committed OpenAPI 3.x or Swagger 2.0 document, JSON or
YAML, and lists the HTTP API it declares: every operation with its parameters,
request body and responses, every named schema with its properties, and every
security scheme. When you compare two revisions in a pull request, it answers
one question: how does this change the API's contract?

<!-- generated: facts -->

- ID: `openapi-spec`
- Extraction schema: [`api/v0`](../../reference/schemas/api.md)
- Drawn by default with: [`api`](../renderers/api.md)
- Needs `--trust`: No (`none`)
- Default timeout: 30 seconds (`execution.timeoutMs` 30000)
- Suggested when the repository has: `**/openapi.json`, `**/openapi.yaml`,
  `**/openapi.yml`, `**/swagger.json`, `**/swagger.yaml`, `**/swagger.yml`,
  `**/*.json`, `**/*.yaml`, `**/*.yml`

<!-- end generated: facts -->

## When to use it

Use this extractor in any repository that commits an OpenAPI or Swagger
document, whether written by hand or generated from code (ASP.NET's Swashbuckle,
FastAPI, springdoc, NSwag and the like) and checked in. A raw diff of a
generated document is thousands of reordered lines; this lists the operations
and schemas that actually changed, each as a signature.

It reads only the document at each revision: no generator, no toolchain, no
network and no `--trust`, so it is quick on any commit in your history. It shows
what the document says, so a generated document has to be regenerated and
committed for a code change to show up.

## What it reads

Point `document` at the file. `projections explore` proposes one projection per
document: any file named `openapi` or `swagger` (`.json`, `.yaml` or `.yml`),
and any JSON or YAML file whose top level declares `openapi: 3.x` or
`swagger: "2.0"`, skipping tests, fixtures, examples, vendored code and
scaffolding templates. The document is also the projection's scope, so commits
that don't touch it reuse the previous extraction.

Each operation is a row labeled with its method and path (`GET /pets`). Its
signature reads like a function: its `operationId`, its parameters (each with
its location, type and default) and request body, then its responses by status
code:

```text
listPets(query limit?: integer($int32, minimum: 1, maximum: 100) = 20) → 200: Pet[], default: Error
```

Each named schema (`components.schemas`, or Swagger's `definitions`) is a row
too. An object schema contains a row for each of its properties
(`readonly id: integer($int64)`, `tag?: string`) and says which schemas it
extends through `allOf`; other schemas are their type, such as
`"available" | "pending" | "sold"` or `Cat | Dog discriminated by petType`.
Security schemes are rows such as `oauth2 implicit(read:pets, write:pets)`.

Wherever the document references a schema with `$ref`, it reads as the schema's
name. Shared parameters, responses and request bodies are followed into the
operations that use them.

## Options

<!-- generated: inputs -->

| Input      | Meaning                                                        |
| ---------- | -------------------------------------------------------------- |
| `document` | Path of the OpenAPI 3.x or Swagger 2.0 document, JSON or YAML. |

<!-- end generated: inputs -->

## What a comparison shows

The [`api`](../renderers/api.md) renderer lists operations, then schemas with
their properties, then security schemes.

- **Added or removed operations**, schemas, properties and security schemes.
- **Modified operations**: a parameter added, removed, renamed or retyped, a
  constraint or default changed, a request body or response changed, an
  operation deprecated or put under different security. Changed parts of the
  signature are struck through and underlined in place.
- **Modified schemas and properties**: a property retyped or made required, an
  enum gaining a value, a schema extending another.

Operations are identified by their `operationId`, so moving one to a new path
shows as a modification rather than a removal and an addition. Because schemas
read as their names, a change to a shared schema such as `Pet` shows once, on
`Pet` and its properties, not again on every operation that returns a `Pet`.

The summary bar shows the total count and changes (`25 declarations +4 −1 ~3`).

## Start from this definition

<!-- generated: definition -->

```json
{
  "extractor": "openapi-spec",
  "id": "openapi-spec",
  "inputs": {
    "document": "openapi.yaml"
  },
  "renderer": "api",
  "title": "OpenAPI"
}
```

<!-- end generated: definition -->

## Limitations

- Only the document itself is read. A `$ref` to another file reads as the name
  it points at, and isn't followed; a diagnostic names it.
- Summaries, descriptions, examples and `x-` extensions aren't extracted, so
  documentation-only edits show no change.
- Servers, callbacks, links, response headers and parameter serialization
  (`style`, `explode`) aren't described.
- Changes aren't classified as breaking or compatible: the
  [`api-compatibility`](../../../packages/comparators/api-compatibility/README.md)
  comparator has no rules for HTTP APIs.
- The `api` renderer displays up to 500 declarations (putting changed ones first
  in a comparison); the host's table view shows all of them.

## Related

- [`api`](../renderers/api.md) — the renderer that lists the operations and
  schemas.
- [`rails-routes`](rails-routes.md) — a Rails application's routes, read from
  `config/routes.rb`.
- [The default comparator](../comparators/default.md) — determines what changed
  between revisions.

## How it works

See the [package README](../../../packages/extractors/openapi-spec/README.md)
for how the document is read, how types are written and how the extraction is
structured.

## Build your own

Consider writing a custom extractor if the committed document doesn't capture
what you need:

- **An API that isn't committed as a document**, generated at build time by
  running the application or its generator with `--trust`. Comparing history
  then needs an environment that can build each revision.
- **Several documents as one API**, such as one per service or one split across
  files with `$ref`s between them, merged before listing.
- **Breaking-change rules for your API**, a comparator file classifying each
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
