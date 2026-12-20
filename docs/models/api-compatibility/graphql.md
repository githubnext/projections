# GraphQL: graphql-js's rules

This page is part of [API compatibility](../api-compatibility.md): the rules for
one ecosystem.

graphql-js's `findBreakingChanges` and `findDangerousChanges`, the reference
implementation's, compare two built schemas at once, so a comparator can't call
them. `graphql-schema` reads each revision's SDL without running JavaScript, and
the comparator reproduces both functions' rules over its facts. Their breaking
changes are `breaking`, under graphql-js's change type as the rule; their
dangerous changes are `additive`, or `unknown` for a changed default, whose
effect depends on the requests. A GraphQL schema has no binary boundary, so its
breaks carry no sub-kind.

Contract (`graphql`):

<!-- prettier-ignore -->
| Fact | On | From the schema |
|---|---|---|
| `declaration` (`term`) | all | `type` (`object`, `input`, `scalar`), `interface`, `union`, `enum`; `field` (`field`, `input-field`); `variant` (`enum-value`); `macro` (`directive`); `module` (`schema`) |
| `visibility` | all | `public`: everything a schema declares is visible to clients |
| `type` | fields, input fields, unions | The type as SDL writes it (`[Post!]!`); a union's members as its constituents |
| `signatures` | fields and directives with arguments | Each argument as a parameter: its type, `default`, and `optional` unless it is non-null without a default |
| `optional` | input fields | A request may leave it out: nullable, or with a default |
| `supertypes` | objects, interfaces | The interfaces it implements (`implements`) |
| `native.default` | input fields | Its default |
| `native.repeatable`, `native.locations` | directives | Whether it is repeatable; where it can be used |
| `native.roots` | `schema` | Each root operation type, by operation |

Arguments, union members, interfaces and directive locations are written in name
order, since GraphQL ignores their order: reordering them in the source changes
only the signature, a `presentation` change. The directives applied to a
declaration aren't contract facts: they are its attributes (`data.attributes`),
`deprecated` with its reason, so a change to one shows once, and the rules read
them there.

<!-- prettier-ignore -->
| Rule | Change | Level |
|---|---|---|
| `TYPE_REMOVED`, `FIELD_REMOVED`, `VALUE_REMOVED_FROM_ENUM`, `DIRECTIVE_REMOVED` | A type, field, input field, enum value or directive is removed | `breaking` |
| `TYPE_CHANGED_KIND` | A type becomes another kind of type (an object an interface) | `breaking` |
| `FIELD_CHANGED_KIND` | A field's type changes so clients can't read it (`String!` to `String`, another named type), or an input field's so requests can't give it | `breaking`; a field made non-null, or an input field made nullable: `compatible` |
| `ARG_REMOVED`, `REQUIRED_ARG_ADDED` | An argument is removed, or a required one added | `breaking` |
| `ARG_CHANGED_KIND` | An argument's type changes so requests can't give it | `breaking`; made nullable: `compatible` |
| `REQUIRED_INPUT_FIELD_ADDED` | A required field is added to an input type | `breaking` |
| `IMPLEMENTED_INTERFACE_REMOVED`, `TYPE_REMOVED_FROM_UNION` | A type no longer implements an interface, or a union loses a member | `breaking` |
| `DIRECTIVE_ARG_REMOVED`, `REQUIRED_DIRECTIVE_ARG_ADDED`, `DIRECTIVE_REPEATABLE_REMOVED`, `DIRECTIVE_LOCATION_REMOVED` | A directive loses an argument, repeatability or a location, or gains a required argument | `breaking` |
| `root-removed`, `root-changed` | A root operation type is removed or changed | `breaking` |
| `VALUE_ADDED_TO_ENUM`, `TYPE_ADDED_TO_UNION`, `OPTIONAL_ARG_ADDED`, `OPTIONAL_INPUT_FIELD_ADDED`, `IMPLEMENTED_INTERFACE_ADDED` | graphql-js's dangerous additions | `additive` |
| `default-removed` | A non-null argument (a field's or a directive's) or input field loses its default, so requests that leave it out fail | `breaking` |
| `ARG_DEFAULT_VALUE_CHANGE`, `input-field-default-changed` | Any other change to an argument's or input field's default | `unknown` |
| `directives` | The directives applied to a declaration change, or a repeated one moves among the others | `unknown`: they are the server's to interpret |
| `deprecated`, `description` | A declaration or an argument is deprecated or no longer is, or only its description or its arguments' change | `compatible` |
| `added` | Anything else is added | `additive` |

The type rules are graphql-js's: a field's type is safe to change when it keeps
its named type and list nesting and only becomes non-null at some level; an
argument's or input field's, when it only becomes nullable. Not reproduced:
graphql-js's check of whether a changed default is equal after coercion (two
defaults written differently are a change), and anything that needs the server,
such as what an applied directive does.
