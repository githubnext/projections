---
description: An OpenAPI 3.x or Swagger 2.0 document's operations, schemas and security schemes (api/v0)
---

# OpenAPI — `api/v0`

`openapi-spec` describes the HTTP API a committed OpenAPI 3.x or Swagger 2.0
document declares, JSON or YAML: one `operation` per operation, one `schema` per
named schema with a `property` for each property it declares, and one
`security-scheme` per security scheme. The
[`api`](../../renderers/api/README.md) renderer lists them, each with a
signature that reads like a declaration in code.

```json
{
  "id": "api",
  "extractor": "openapi-spec",
  "inputs": {"document": "api/openapi.yaml"}
}
```

- `inputs.document`: the document's path. Explore proposes one projection per
  document it finds: a file named `openapi` or `swagger` (`.json`, `.yaml`,
  `.yml`), or any JSON or YAML file whose top level declares `openapi: 3.x` or
  `swagger: "2.0"`, outside tests, fixtures, examples, vendored code and
  scaffolding templates.

## How the document is read

Statically, and only the document: no generator, toolchain, network or trust, so
it is quick and works on every revision. The input is also the projection's
[scope](../../../docs/runner/execution.md#scopes), so a commit that doesn't
touch the document reuses its extraction.

- JSON is parsed by the Engine, YAML by the SDK's `parse_yaml` (YAML 1.2's core
  schema, so YAML's unquoted `swagger: 2.0` reads as Swagger 2.0).
- Local `$ref`s (`#/components/parameters/limit`, `#/responses/NotFound`, a path
  item in `#/components/pathItems`) are followed for parameters, request bodies,
  responses, path items and security schemes, up to 16 in a chain. A `$ref` to a
  schema is not followed: it reads as the schema's name, `Pet`, so a change to a
  shared schema shows once, on that schema, not on every operation that uses it.
- A `$ref` to another file (`common.yaml#/components/schemas/Error`) reads as
  the name it points at and isn't followed; a diagnostic names it, as it does a
  local `$ref` that points at nothing.

## What the extraction contains

Swagger 2.0 and OpenAPI 3.x read alike: `definitions` are schemas as
`components.schemas` are, `securityDefinitions` security schemes, and a Swagger
`in: body` parameter or its `formData` fields the request body.

- `operation`: identified by its `operationId`, `operation:listPets`, so moving
  it to another path is a modification, not a removal and an addition. An
  operation without an `operationId`, or whose `operationId` another operation
  shares (with a diagnostic), is identified by method and path,
  `operation:GET /pets/{petId}`. Its label is its method and path. Its signature
  is its `operationId`, its parameters and request body, then its responses:

  ```text
  listPets(query limit?: integer($int32, minimum: 1, maximum: 100) = 20) → 200: Pet[], default: Error
  ```

  Parameters are listed by location (path, in the order the path names them,
  then query, header and cookie, each by name), each with its location, `?` when
  it is optional, its type and its default; the path item's parameters apply,
  and the operation's own override them. The body is `body` (`body?` when it is
  optional). Media types are written after a type unless they are only
  `application/json`: `body: NewPet (application/json, application/xml)`.
  Responses are listed by status code, ranges (`5XX`) then `default` after
  numbers, each with its content's type. `deprecated` precedes a deprecated
  operation or parameter. Data: `signature`, `method`, `path`, `operationId`,
  `tags` and `security`, the requirements it is under (its own, else the
  document's), each alternative its schemes joined with `+` and `anonymous` for
  an empty one.

- `webhook`: an OpenAPI 3.1 webhook, as an operation, identified by its name and
  method, `webhook:newPet POST`, with `webhook` in place of `path`.
- `schema`: identified by its name, `schema:Pet`. An object schema with
  properties reads `object`, with its constraints, what additional properties it
  allows and the schemas it extends, those its `allOf` references
  (`object extends Pet`), and contains its properties. Any other schema is its
  type expression: `"available" | "pending" | "sold"`, `Cat | Dog`, `Pet[]`. A
  discriminator is written after it: `discriminated by petType`.
- `property`: identified by its schema's ID, a space and its name,
  `schema:Pet id`, so a schema's properties follow it. Its signature is a
  member, `readonly id: integer($int64)`, `tag?: string`,
  `indoor?: boolean = true`. The properties of an `allOf`'s inline members are
  the schema's own; a referenced member's are that schema's.
- `security-scheme`: identified by its name, `security:petstore_auth`; its
  signature is its type and how it is used: `apiKey in header X-API-Key`,
  `http bearer (JWT)`, `oauth2 implicit(read:pets, write:pets)`.

Types are written as type expressions: a reference is the schema's name;
`format` and validation keywords follow the type,
`string($uuid, maxLength: 36)`; an array is its item type and `[]`; an enum or
`const` its literals joined with `|`; `oneOf` a union, `allOf` an intersection
(`&`) and `anyOf` `anyOf(Cat, Dog)`; `nullable`, `x-nullable` and a `null` type
or alternative add `| null`; an inline object is its members,
`{ id: integer, tag?: string }` (`{…}` beyond three levels), and a map
`{[key: string]: Pet}`.

Every item's evidence names the document. Metadata records the document, the
specification and its version, the API's title and version, and the extraction's
limitations.

## What it leaves out

Summaries, descriptions, examples and extensions (`x-*`) aren't extracted, so
editing documentation changes nothing. Neither are servers, callbacks, links,
response headers and parameter serialization (`style`, `explode`). Declarations
carry no `data.contract`, so the
[`api-compatibility`](../../comparators/api-compatibility/README.md) comparator
doesn't classify their changes.

## Tests

```sh
cargo test -p projections-extractor-openapi-spec
```

`tests/fixtures/petstore` is an OpenAPI 3.0 YAML document at two revisions;
their extractions are goldens and the api renderer's OpenAPI scenario
(`PROJECTIONS_UPDATE_GOLDEN=1` rewrites them). `tests/fixtures/swagger` is a
Swagger 2.0 JSON document.
