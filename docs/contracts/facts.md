# Facts

A gatherer collects facts about one revision; a library reads them and composes
passes over them. For .NET, the gatherer is the prebuilt helper that loads the
application in its own process, and the libraries are C# packages of the .NET
SDK. The gatherer draws nothing, and the library never loads the application, so
an extension compiles against the SDK and the library alone. See
[the facts seam](../design/proposals/extractor-sdks.md#the-facts-seam) for why.

## The document

A facts document is `https://schemas.projections.githubnext.com/facts/v0.json`:
an envelope naming the gatherer, around one flat array of facts.

```json
{
  "factsVersion": 0,
  "gatherer": {"name": "dotnet-helper", "version": "0.8.0"},
  "facts": [
    {"kind": "efcore.entity", "id": "entity:Billing.Invoice", "clrType": "Billing.Invoice", "name": "Billing.Invoice", "tables": ["table:[null,\"invoices\"]"]},
    {"kind": "source.location", "of": "entity:Billing.Invoice", "path": "src/Billing/Invoice.cs", "line": 12}
  ]
}
```

- Every fact has a `kind`, namespaced by the library that reads it
  (`efcore.entity`) or shared by every library (`source.location`). When other
  facts refer to it, it also has an `id`, unique in the document.
- Facts refer to each other by ID, never by nesting, so a new kind can say more
  about an existing fact without changing that fact's kind.
- The gatherer writes facts in a stable order: by kind, then ID, then each
  fact's canonical JSON, so the same revision gives the same bytes.

Only the envelope has a version. `factsVersion` covers the array and the
gatherer's name and version, and adding, changing or retiring a kind never
changes it.

## Kinds

Each kind has its own schema, published at its name:
`https://schemas.projections.githubnext.com/facts/<kind>/v0.json` (for example
`facts/source.location/v0.json`). Its major version stays 0: a kind changes by
its own rules, not by a new major.

1. **Within a kind, only additive changes**: a new optional field. Renaming,
   retyping or removing a field, or adding a required one, is a breaking change.
2. **A breaking change mints a new kind**: `efcore.entity.v2`, or a new name
   when the meaning changed. The gatherer may write both kinds through a
   deprecation window, and drops the old one in a release whose changelog says
   so.
3. **Readers are open-world.** A reader skips kinds and keeps fields it doesn't
   know, so a newer gatherer works with an older library, and an older extension
   with a newer built-in.

| Kind                                                                                                           | Gathered from                                          | Read by                           | Stability    |
| -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ | --------------------------------- | ------------ |
| `source.location`                                                                                              | any gatherer                                           | every library                     | experimental |
| `di.registration`, `di.type`                                                                                   | the application's service collection (the .NET helper) | `DotnetServices` (`dotnet-di`)    | experimental |
| `efcore.table`, `efcore.column`, `efcore.key`, `efcore.index`, `efcore.check-constraint`, `efcore.foreign-key` | EF Core's relational model (the .NET helper)           | `EfCore` (`efcore-schema`)        | experimental |
| `efcore.entity`, `efcore.property`                                                                             | EF Core's entity model (the .NET helper)               | `EfCore` (`efcore-schema`)        | experimental |
| `api.assembly`, `api.symbol`                                                                                   | the C# compilation (the .NET helper)                   | `PublicApi` (`dotnet-public-api`) | experimental |

A kind becomes stable in the release where its library's `Defaults` draw the
built-in from it, extraction for extraction, and an example convention reads it;
until then it is experimental. The relational model's kinds and the entity
model's are linked by ID (an `efcore.property` names its `efcore.column`s), so a
convention can start from a CLR type and reach the table it maps to. An
attribute's arguments (`di.type`) are typed constants, `{"type", "value"}`, so a
convention matches on the argument's type as well as its value.

### Experimental kinds

A kind whose schema says `"stability": "experimental"` makes no promise: it may
change or go in any release, so a new fact can be iterated on and stabilized
later, when the rules above start to apply. `stability` is an annotation that
validates nothing; a strict validator, such as Ajv in strict mode, needs it
registered as a keyword.

The .NET SDK marks an experimental kind's class
`[Experimental("PROJECTIONS0001")]`, so code that reads it gets a diagnostic it
has to suppress, saying it knows.

### The compatibility gate

`npm run check:facts` holds stable kinds to the rules above. For each kind that
was stable in the last release, the newest `vMAJOR.MINOR.PATCH` tag reachable
from HEAD (release candidates don't count), it reads the kind's schema at that
tag and compares it with this checkout's. A kind that didn't exist or was
experimental in the release imposes nothing.

The gate is conservative: it passes only what it can prove additive keyword by
keyword, and reports any other change, naming the kind and the location of each
problem. Stable kinds rarely change, so a maintainer can read a report that
turns out to be harmless, but a breaking change that passed would reach every
library built against the release. It fails on:

- a property removed, or retyped: its `type` or `const` changed, an enum value
  or null no longer allowed;
- a newly required property;
- a constraint added or tightened: a higher minimum, a lower maximum, a new or
  changed `pattern`, `uniqueItems`, or `additionalProperties` turned false;
- an `anyOf` branch removed or narrowed, paired by position (one added at the
  end passes);
- any change to a `oneOf`'s branches: `oneOf` rejects a value two branches
  accept, and the gate doesn't try to prove that changed branches can't overlap;
- an `anyOf`, `oneOf` or `$ref` added, or a `$ref` retargeted to a schema that
  may reject more;
- any change to a keyword the gate doesn't model, such as `allOf`, `not`, `if`,
  `format` or `patternProperties`.

Every keyword is compared as a constraint of its own, through nested properties,
items, `additionalProperties`, `anyOf` branches and `$defs`: the keywords beside
a `$ref` are compared as a schema of their own, and its target separately. A
`$ref` to a schema this repository publishes (`facts/v0.json#/$defs/id`,
`api/v0.json#/$defs/contract`) is followed into that schema as each revision has
it, so a change to a shared definition counts against every stable kind that
uses it. Each pair of targets is compared once, which also ends a recursive
definition. A new kind, a new optional property (rule 1), a `$ref` or combinator
removed and a constraint loosened pass.

A stable kind can be dropped, or made experimental again, only once it is
deprecated: its schema says `"deprecated": true` at its root (the kind generator
can't write it yet). Before any release with facts, or with no stable kind, the
gate passes and says so.

Run it locally with `npm run check:facts`, or
`node tools/scripts/check-facts-compatibility.mjs --base <revision>` to compare
with another revision. `tools check` runs it when a schema or the gate changes.
CI's checkouts are shallow and have no tags, so there the gate asks `origin` for
its release tags and fetches the newest one at or below the checkout's release
version alone.

## Reading facts in .NET

`Facts.Read` reads a document with the kinds a library types; every other kind
is an `UnknownFact`, kept as it was read. A pass looks facts up by kind or by
ID, and `Write` gives every fact back as JSON, unchanged:

```csharp
var facts = Facts.Read(json, SharedFacts.Kinds.With(EfCoreFacts.Kinds));
foreach (var location in facts.OfKind<SourceLocation>())
{
    var subject = facts.ById(location.Of);
}
```

Each kind's class is generated from its schema by `tools/sdkgen`, with each
library's set of kinds (`SharedFacts.Kinds` for the shared ones). Reading fails,
naming the fact, when two facts have one ID, when a fact has no kind, or when a
fact of a known kind doesn't match its schema.
