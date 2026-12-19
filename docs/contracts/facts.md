# Facts

Status: under the
[extractor SDKs proposal](../design/proposals/extractor-sdks.md#helpers-stay-inside-the-extractor),
this document becomes the .NET extractors' private format between their helper
and their C# code, not a contract core reads or versions.

A gatherer collects facts about one revision; a library reads them and composes
stages over them. For .NET, the gatherer is the prebuilt helper that loads the
application in its own process, and the libraries are C# packages of the .NET
SDK. The gatherer draws nothing, and the library never loads the application, so
an extension compiles against the SDK and the library alone. See
[helpers stay inside the extractor](../design/proposals/extractor-sdks.md#helpers-stay-inside-the-extractor)
for why.

## The document

A facts document is `https://schemas.projections.githubnext.com/facts/v0.json`:
an envelope naming the gatherer, around one flat array of facts.

```json
{
  "factsVersion": 0,
  "gatherer": {"name": "dotnet-helper", "version": "0.8.0"},
  "facts": [
    {"kind": "efcore.entity", "id": "entity:Billing.Invoice", "clrType": "Billing.Invoice", "table": "invoices"},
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

| Kind              | Reads it      | Stability    |
| ----------------- | ------------- | ------------ |
| `source.location` | every library | experimental |

### Experimental kinds

A kind whose schema says `"stability": "experimental"` makes no promise: it may
change or go in any release, so a new fact can be iterated on and stabilized
later, when the rules above start to apply. `stability` is an annotation that
validates nothing; a strict validator, such as Ajv in strict mode, needs it
registered as a keyword.

The .NET SDK marks an experimental kind's class
`[Experimental("PROJECTIONS0001")]`, so code that reads it gets a diagnostic it
has to suppress, saying it knows.

## Reading facts in .NET

`Facts.Read` reads a document with the kinds a library types; every other kind
is an `UnknownFact`, kept as it was read. A stage looks facts up by kind or by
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
