# API compatibility: MCP servers

Status: **adopted**. The `mcp` rules of the
[`api-compatibility` comparator](../../packages/comparators/api-compatibility),
part of [API compatibility](api-compatibility.md), for the surface the
[`mcp-server`](../builtins/extractors/mcp-server.md) built-in extracts.

An MCP server's surface has no official compatibility rules, and no compiler to
reproduce. A client lists the server's tools, prompts and resources and calls
them by name, passing a tool's inputs and a prompt's arguments as a JSON object,
so the rules are the shared ones plus how such a call fails: parameters are
compared by name, never by position, and their JSON Schema types by
assignability over their constituents, as TypeScript's rules compare them (an
integer is a number, an integral number literal an integer, a literal its
primitive, and `boolean` the same as `true | false`; an unconstrained type,
`any`, accepts everything, so narrowing it breaks). The
[`mcp-server`](../../packages/extractors/mcp-server/README.md) extractor writes
the facts.

Contract (`mcp`):

<!-- prettier-ignore -->
| Fact | On | From the server's listing |
|---|---|---|
| `declaration` (`term`) | all | `function` (`tool`, `prompt`, `resource-template`), `constant` (`resource`) |
| `visibility` | all | `public`: a client sees everything the server lists |
| `signatures[0].parameters` | tools, prompts, templates | A tool's `inputSchema` properties (`optional` unless `required`, `default`, and constraints such as `maximum: 50` as `attributes`); a prompt's arguments; a template's variables, those of a query expansion (`{?q}`) optional |
| `signatures[0].returns` | tools, prompts, templates | A tool's `outputSchema` type, or `content`; `messages`; a template's MIME type |
| `type` | resources | Its MIME type |
| `attributes` | tools | Its annotations other than its title (`readOnlyHint: true`) |
| `native.inputResidue`, `native.outputResidue` | tools | What its schemas say beyond their types and its parameters' defaults and constraints (`additionalProperties`, a nested `pattern`, a `oneOf`, an alternative's `required`): the input schema's own and each property's, and the output schema's, as canonical JSON |
| `native.inputShape`, `native.outputShape` | tools | Its schemas without their documentation keywords (`description`, `title`, `examples`, …), as canonical JSON |

The shared `removed`, `added`, `renamed` and `unclassified` rules apply as they
do everywhere. Reused by name from the TypeScript rules, with the parameters
paired by name:

<!-- prettier-ignore -->
| Rule | Change | Level |
|---|---|---|
| `removed` | A tool, prompt, resource or template is removed | `breaking` |
| `added` | One is added | `additive` |
| `required-parameter-added` | An input, argument or variable is now required (new, or optional before) | `breaking` |
| `parameter-removed` | An input or argument is removed; a call passing it may fail | `breaking` |
| `parameter-added` | An optional input or argument is added | `additive` |
| `parameter-optional` | A required one becomes optional | `additive` |
| `parameter-narrowed` | It no longer accepts some of what it did (`string` to `"a" \| "b"`, `number` to `integer`) | `breaking` |
| `parameter-widened` | It accepts more (`integer` to `number`, a new union member) | `additive` |
| `parameter-type` | Its type changed to one that accepts the same values | `compatible`; where constituents can't tell (objects, arrays): `unknown` |

Added for MCP:

<!-- prettier-ignore -->
| Rule | Change | Level |
|---|---|---|
| `parameter-constraints` | A parameter's constraints change (`maximum`, `pattern`, `format`, …) | `unknown` |
| `parameter-default` | A parameter's default changes | `compatible` |
| `output-schema` | A tool gains an output schema | `additive`; loses it: `breaking` |
| `return-type` | What it returns changes otherwise | `unknown` |
| `input-schema`, `output-schema` | A schema's residue changes (its own, or that of a property both revisions have), whatever else the rules found | `unknown` |
| `mime-type` | A resource's MIME type changes | `unknown` |
| `annotations` | A tool's annotations change | `compatible` |
| `title`, `name`, `description`, `documentation` | Its title, a resource's name, its description, or only its inputs' descriptions change | `compatible` |

A description is what a client's model reads to choose a tool, so its change is
compatible but never invisible: the renderer shows it as a word diff.
