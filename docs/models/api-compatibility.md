# API compatibility

Status: **adopted** for `api/v0`. Implemented by the
[`api-compatibility` comparator](../../packages/comparators/api-compatibility),
the `contract` facts produced by `dotnet-public-api`, `typescript-public-api`,
`rust-public-api`, `go-public-api`, `graphql-schema`, `swift-public-api`
(Swift's language-specific rules aren't modeled yet, so its changes use the
shared rules) and `mcp-server` (an MCP server's surface; see
[MCP](#mcp-calls-by-name)), and the
[`api` renderer](../../packages/renderers/api).

When reviewing an API projection, there is one question you want answered first:
**does this change break anyone using the API?** This document explains where
that answer is computed, what it reports, and where it draws the line on what it
can't know.

## The answer: a classification per change

Every changed declaration receives one **compatibility level**:

<!-- prettier-ignore -->
| Level | Meaning | Typical version bump |
|---|---|---|
| `breaking` | Some valid consumer stops compiling, linking or running correctly against the new revision | Major |
| `additive` | New surface that consumers can opt into; nothing that worked stops working | Minor |
| `compatible` | A change that neither breaks consumers nor adds surface (a narrowed return type, a nullability annotation) | Patch |
| `unknown` | The rules can't decide; a person has to look | — |

When relevant, a breaking classification also says **how** it breaks: `binary`
(code compiled against the old revision fails against the new one without
recompiling) or `source` (code fails to compile or compiles with a different
meaning). Only .NET has a binary compatibility boundary distinct from source;
TypeScript, Rust, and Go consumers recompile from source, so their breaks carry
no sub-kind.

Each classification includes a plain-language **reason** ("Return type changed
from `string` to `int`") and the **rule** behind it — an official diagnostic ID
(`CP0002`), an anchor from an official compatibility reference
(`enum-variant-new`), or our own rule name when none exists
(`required-parameter-added`).

## Where it is computed

### The official tools need both revisions at once

Most ecosystems have an official or de facto compatibility checker:

<!-- prettier-ignore -->
| Ecosystem | Tool | What it compares |
|---|---|---|
| .NET | ApiCompat (`Microsoft.DotNet.ApiCompat`, SDK package validation) | Two assemblies |
| TypeScript | None official. `checker.isTypeAssignableTo` answers assignability, but only for two types in **one** program; API Extractor reports exist without a standard for what breaks | — |
| Rust | cargo-semver-checks, implementing the [Cargo SemVer reference](https://doc.rust-lang.org/cargo/reference/semver.html) | Two rustdoc JSON documents |
| Go | `golang.org/x/exp/apidiff`, the Go team's tool | Two package export data sets |
| GraphQL | graphql-js's `findBreakingChanges` and `findDangerousChanges` | Two built schemas |

Every one of these tools is a native **two-revision** program, and Projections
intentionally has no slot for that:

- **Extractors** see only one revision at a time. That's what keeps extractions
  deterministic, cacheable, and reusable in any pairing — reviewers pick which
  two revisions to compare at viewing time (base vs. head, or the last two
  pushes), and precomputing every pair doesn't scale.
- **Comparators** see both extractions, but run as sandboxed rules with no
  filesystem, process, or network access. They can't invoke `dotnet`, `cargo`,
  or `go`.

Supporting those tools directly would require a third component kind — a native,
trusted, two-revision step precomputed for a fixed pair. That breaks
viewing-time comparisons and can't be verified by rerunning, so we ruled it out.

### The decision: compiler facts per revision, official rules per comparison

Because compatibility is a **comparison-level** judgment, it belongs in a
comparator, split along the existing architecture:

```
  revision ──▶ extractor (the ecosystem's own compiler) ──▶ declarations + contract facts ─┐
                                                                                           ├─▶ api-compatibility comparator ──▶ comparison + classification
  revision ──▶ extractor (the ecosystem's own compiler) ──▶ declarations + contract facts ─┘
```

1. **Extractors stay single-revision and deterministic.** Each `*-public-api`
   extractor already asks the ecosystem's compiler (Roslyn, the repo's `tsc`,
   rustdoc, `go/types`) for the public API. It also records each declaration's
   **contract** — the compiler facts official compatibility rules inspect, like
   accessibility, `virtual`, the full base-type chain, parameter names, default
   interface implementations, Rust's `#[non_exhaustive]`, Go struct
   comparability, or unexported interface methods. Everything comes from the
   compiler for that single revision, never guessed from text.
2. **The comparator applies the official rules** across the two contracts.
   `api-compatibility` is a regular comparator file
   ([`api-compatibility.comparator.yaml`](../../packages/comparators/api-compatibility/api-compatibility.comparator.yaml))
   loaded with no special privileges. It ships with the CLI as a built-in
   comparator, which a definition names by ID
   (`"comparator": "api-compatibility"`) and explore proposes for the Go, .NET,
   TypeScript and Rust extractors. It layers classifications onto the default
   baseline without altering correspondence or ordering.

Why not hash each declaration into binary- and source-relevant **fingerprints**?
A hash only tells you _that_ something changed, never _whether it's safe_:
adding an optional parameter and removing a required one both change the hash.
The comparator needs the underlying facts.

Why not embed raw tool inputs (reference assemblies, rustdoc JSON, apidiff
export data) in extraction metadata? The sandboxed comparator still couldn't run
the native tool, the blobs are huge, and we'd still have to reimplement the
rules anyway.

Here are the tradeoffs, candidly:

- The rules are **reproduced, not invoked**. Each ecosystem section below spells
  out which official rules are covered and which aren't. Anything outside them
  is marked `unknown`, never guessed.
- **Hosted views** classify changes too, running the comparator file from the
  PR's base revision in the sandboxed interpreter so a PR can't rewrite its own
  compatibility rules.
- Teams can still run the official tool in CI alongside Projections; this
  doesn't replace it as a release gate.

## Model (`api/v0`)

### Declaration contract

An `api/v0` entity can carry a `data.contract` object of compiler facts. Because
it is part of the entity's content, a contract change marks the declaration
`modified` even if its printed signature looks identical (for example, when a
base class gains a new base or an interface drops its only unexported method).
Extractors only emit facts their compiler actually reports.

The contract describes declarations in language-neutral terms defined in the
[schema reference](../reference/schemas/api.md#contract) and validated by the
Engine (wrong types or unknown fields fail at their path). Every contract names
its kind twice: `declaration` is the shared cross-language kind (`class`,
`interface`, `function`, `method`, `property`, `field`, `variant`, `constant`,
and so on), while `term` is the ecosystem's native word (Rust's `trait-method`,
Go's `func`, .NET's `record class`). Changing `term` counts as a kind change.
The remaining shared facts are:

<!-- prettier-ignore -->
| Fact | Meaning |
|---|---|
| `visibility` | `public`, or `protected` when only subclasses can use it; every contract states it |
| `static`, `abstract`, `sealed`, `readonly`, `required`, `optional` | It belongs to its type; implementers or subclasses must provide it; consumers can't inherit or implement it; consumers can't assign it; creating an instance must set it; it may be absent |
| `nonExhaustive`, `hiddenMembers` | It may gain variants or fields without a breaking change; it has fields or variants consumers can't see |
| `type` | Its type: of a field, property, variable, constant or event, the type an alias names, or the type an implementation is for |
| `value`, `underlying`, `source` | A constant's or enum member's value; the type an enum or defined type is represented by; what a re-export re-exports |
| `access` | A property's accessors (`read`, `write`, `init`), each with its visibility |
| `signatures` | How it is called: parameters (`name`, `type`, `optional`, `variadic`, `default`, and `passing`: by `value` or a .NET reference kind), `returns` and `typeParameters`; one per overload |
| `typeParameters`, `constraints` | Generic parameters (`name`, `constraints`, `default`, a value parameter's `type`); what an associated type must satisfy |
| `supertypes` | What it derives from (`extends`) or implements (`implements`) |
| `attributes` | Attributes or annotations as written; parameters and return values have their own |

Types where values flow (`type`, parameter types, `returns`) take the shape
`{text, union?}` — the language's rendered type text plus resolved union
constituents when available. Facts needed by only one ecosystem live under
`native` (documented per ecosystem below) and are ignored by other ecosystems'
rules. False booleans and empty lists are omitted.

The extraction's `metadata.ecosystem` selects the rule set (`dotnet`,
`typescript`, `rust`, or `go`). If it or the contracts are absent, the
comparator falls back to the shared rules and notes that in `notices`. Missing
facts cause rules that depend on them to return `unknown`.

### Comparison metadata

The comparator returns the baseline comparison enriched with two additions:

- Each entity change's `summary` holds a single-sentence classification so table
  and text views display it even without the `api` renderer.
- `metadata.compatibility` records the full structured breakdown:

```json
{
  "version": 0,
  "ecosystem": "dotnet",
  "rules": "ApiCompat (default mode), reproduced",
  "counts": {"breaking": 2, "additive": 5, "compatible": 1, "unknown": 0},
  "changes": {
    "api:Http:M:Http.Client.Send(Http.Request)": {
      "level": "breaking",
      "kinds": ["binary", "source"],
      "reason": "Return type changed from Response to Task<Response>",
      "findings": [
        {"level": "breaking", "kinds": ["binary", "source"], "rule": "CP0002",
         "reason": "Return type changed from Response to Task<Response>"}
      ]
    }
  },
  "notices": []
}
```

`changes` is keyed by comparison change ID and covers every entity change
(relationship changes aren't classified because `contains` edges just mirror
declarations). Each change's `level` is its most severe finding (`breaking`,
then `unknown`, `additive`, `compatible`), `kinds` unions the kinds of its
breaking findings, and `reason` joins the most severe findings' reasons.
`notices` holds up to 20 sentences about the classification as a whole, such as
missing contracts or an unrecognized ecosystem.

### Rules every ecosystem shares

<!-- prettier-ignore -->
| Change | Level | Rule |
|---|---|---|
| A declaration is removed | `breaking` (.NET: binary and source) | `removed` |
| A declaration is renamed or moved (`declared`, `split` or `merge` correspondence) | `breaking`; code naming the old identity fails | `renamed` |
| A declaration is added | `additive`, unless an ecosystem rule below says adding it breaks | `added` |
| Only a declaration's attributes (`data.attributes`) change, such as the crate a Rust item is re-exported from | `compatible` | `attributes` |
| A declaration changes and no rule explains it | `unknown` | `unclassified` |

## .NET: ApiCompat's default mode, reproduced

Because ApiCompat requires both compiled assemblies and can't run inside a
sandboxed comparator, we reproduce the rules of
`Microsoft.DotNet.ApiCompatibility` (the engine behind SDK package validation
and `Microsoft.DotNet.ApiCompat.Tool`) in its **default, non-strict mode with
two opt-in rules enabled** (`ApiCompatEnableRuleCannotChangeParameterName` and
`ApiCompatEnableRuleAttributesMustMatch`), since renamed parameters break named
arguments and attributes alter runtime behavior. Facts come from Roslyn after
replaying the project's build, and rule IDs match the
[package validation diagnostic IDs](https://learn.microsoft.com/dotnet/fundamentals/apicompat/diagnostic-ids).

Contract (`dotnet`):

<!-- prettier-ignore -->
| Fact | On | From Roslyn |
|---|---|---|
| `declaration` (`term`) | all | Types: `class` (`class`, `record class`), `struct` (`struct`, `record struct`), `interface`, `enum`, `type` (`delegate`). Members: `method`, `constructor`, `property`, `event`, `field`, `constant` (`const`), `variant` (`enum member`) |
| `visibility` | all | `public`, or `protected` for `protected` and `protected internal` (ApiCompat normalizes it so) |
| `sealed` | types | Effectively sealed: sealed, static, or without an accessible constructor |
| `abstract`, `static` | all | Roslyn's modifiers (a type's `abstract` only for classes) |
| `supertypes` | types | Every ancestor class (`extends`, nearest first, without `System.Object`), then every implemented interface (`implements`, sorted) |
| `underlying` | enums | The underlying integral type |
| `typeParameters` | generic types; generic methods' signatures | Constraints as `class`, `struct`, `unmanaged`, `notnull`, `new()` or a type |
| `type` | properties, fields, events | The type, without nullable annotations |
| `signatures` | methods, indexers | One: `returns` (a method's return type, an indexer's type) and parameters with `variadic` for `params` and `passing`: `value`, `ref`, `out`, `in` or `ref readonly` |
| `access` | properties | Each accessor's visibility: `read` (get), `write` (set), `init` |
| `readonly`, `required` | fields, properties | Roslyn's modifiers |
| `value` | constants, enum members | The constant value as text |
| `attributes` | all, parameters, return values (`returnAttributes`) | Each attribute as Roslyn writes it |
| `native.virtual`, `native.override`, `native.sealed` | members (`sealed` on types too) | The modifiers, which CP0012, CP0013, CP0018, CP0021 and CP0009's reason distinguish |
| `native.generated` | records | The members the compiler generated for it, each as a declaration would be: its `id`, `kind`, a `label` of its name and parameter types (without nullable annotations) and its contract |

A record's compiler-generated members (`Equals`, `GetHashCode`, `ToString`,
`==`, `!=`, `Deconstruct`, `<Clone>$`, `PrintMembers`, `EqualityContract` and
the copy constructor) aren't declarations: the record implies them, and its
type's `native.generated` names them. Its implicit parameterless constructor is
listed, as a class's is, and so are members it writes by hand.

Nullable reference annotations stay in `data.signature` for display but are
stripped from types and parameters: changing them only causes compiler warnings,
and ApiCompat ignores them too.

<!-- prettier-ignore -->
| Rule | Change | Level |
|---|---|---|
| CP0001 | A type is removed | `breaking` (binary, source) |
| CP0002 | A member is removed, or its type changes (the old member is missing) | `breaking` (binary, source) |
| CP0005 | An abstract member is added to a type that wasn't effectively sealed | `breaking` (binary, source) |
| CP0006 | A member without a default implementation is added to an interface | `breaking` (binary, source) |
| CP0007 | An ancestor class is removed | `breaking` (binary, source) |
| CP0008 | An implemented interface is removed | `breaking` (binary, source) |
| CP0009 | A type becomes effectively sealed | `breaking` (binary, source) |
| CP0010 | An enum's underlying type changes | `breaking` (binary, source) |
| CP0011 | An enum member's value changes | `breaking` (binary) |
| CP0012 | `virtual` is removed (outside an effectively sealed type), or `abstract` is removed without becoming `virtual` | `breaking` (binary, source); in a type that can't be inherited, removing `virtual` or sealing an override is `compatible` |
| CP0014, CP0015 | An attribute is removed, or its arguments change | `breaking` |
| CP0017 | A parameter is renamed (breaks named arguments) | `breaking` (source) |
| CP0018 | `sealed` is added to an interface member, or a `static abstract` one becomes plain `static` | `breaking` (binary, source) |
| CP0019 | Visibility is reduced (`public` to `protected`) | `breaking` (binary, source) |
| CP0021 | A generic constraint is added, or removed outside a sealed type or non-virtual method | `breaking` (binary, source); removed on a sealed type or non-virtual method: `compatible` |
| CP0013, CP0016, CP0020 | `virtual` added, attribute added, visibility expanded: reported only in strict mode | `compatible` |

Additional rules come from the
[.NET breaking change rules](https://github.com/dotnet/runtime/blob/main/docs/coding-guidelines/breaking-change-rules.md)
(rule names in parentheses):

<!-- prettier-ignore -->
| Change | Level |
|---|---|
| A type's kind changes, such as class to struct (`type-kind`) | `breaking` (binary, source) |
| `static` is added or removed (`static`) | `breaking` (binary, source) |
| An existing member becomes `abstract` (`abstract-added`) | `breaking` (binary, source) |
| A constant's value changes (`constant-value`); compiled consumers keep the old value | `breaking` (binary) |
| A property loses an accessor or changes `set` to `init` (`accessor`); gains one: `additive` | `breaking` (binary, source) |
| A parameter's `ref`, `out` or `in` changes (`ref-kind`) | `breaking` (source) |
| A parameter loses its default value or `params` (`parameter-default`); gains one: `additive`; a default's value changes: `compatible` | `breaking` (source) |
| A field becomes `readonly`, or a property `required` (`readonly`, `required`) | `breaking` (source) |
| A record loses a compiler-generated member (CP0002), such as a no longer positional record's `Deconstruct`; gains one (`generated`): `additive` | `breaking` (binary, source) |
| A generated member a record keeps, writes by hand instead or no longer writes by hand: judged by the member rules above (CP0017 for a parameter renamed) | as those rules say; `compatible` (`generated`) when a caller sees no change |
| Only nullable annotations or formatting change (`annotations`) | `compatible` |

Not reproduced: assembly identity (CP0003) and package-level checks (PKV), which
aren't API declarations; members moved up to a base class (ApiCompat accepts
them, whereas the comparator reports removal); and cross-target-framework
comparisons.

## TypeScript: assignability over the checker's types

TypeScript has no official breaking-change standard. The right theoretical test
is type assignability (`checker.isTypeAssignableTo`), but the checker only
evaluates two types inside the same program while an extractor only sees one
revision. Instead, the extractor records each declaration's types **as the
repository's own checker resolves them**: parameter and return types broken into
union constituents, with each literal noting the primitive it widens to. The
comparator checks assignability over those constituents and returns `unknown`
whenever deeper structural reasoning is needed (distinct object types, generics,
conditional or mapped types).

Contract (`typescript`):

<!-- prettier-ignore -->
| Fact | On | From the checker |
|---|---|---|
| `declaration` (`term`) | all | `function`, `variable`, `class`, `interface`, `alias`, `enum`, `module` (`namespace`), `property`, `method`, `constructor`, `index`, `call` or `construct` |
| `signatures` | functions, methods, constructors, call, construct and index members | In overload order; a rest parameter is `variadic`; an index signature's one parameter is its key |
| `type` | variables, aliases, properties, index members | The type with its union constituents |
| `optional`, `readonly`, `static`, `abstract` | members | The member's modifiers |
| `visibility` | all | `protected` for a `protected` member or constructor; otherwise `public` |
| `supertypes` | classes, interfaces | The heritage clauses' types, as `extends` or `implements` |
| `native.nominalBrand`, `native.staticNominalBrand` | classes | It has private instance (static) members, so TypeScript compares it nominally |
| `native.members` | namespaces of types | Its exported members' declaration text, so changing one is a contract change no rule explains (`unknown`) |

Every type is shaped as `{text, union: [{text, primitive?}]}` — the checker's
canonical text plus its union constituents (a single entry for non-unions), with
literal constituents recording the primitive they widen to.

Assignability (`S ⊑ T`) holds when the texts match, `T` contains `any` or
`unknown`, `S` is `never`, or every constituent of `S` either matches a
constituent of `T` or is a literal of a primitive in `T`. It fails **provably**
when a constituent of `S` is a primitive or literal and every constituent of `T`
is too, with none accepting it. Everything else stays undecided.

<!-- prettier-ignore -->
| Rule | Change | Level |
|---|---|---|
| `required-parameter-added`, `parameter-removed` | A call that worked has too few or too many arguments | `breaking` |
| `parameter-narrowed` | An old argument type isn't assignable to the new parameter | `breaking` |
| `return-widened` | The new return type isn't assignable to the old one | `breaking` |
| `parameter-added`, `parameter-widened` | An optional parameter is added, or a parameter accepts more | `additive` |
| `parameter-optional` | A required parameter becomes optional: calls may omit it | `additive` |
| `parameter-renamed` | A parameter is renamed: TypeScript passes arguments by position | `compatible` |
| `return-narrowed` | The return type is narrower | `compatible` |
| `overloads` | Overloads are added, removed or reordered | `unknown`, unless each old overload is matched |
| `member-added` | A required property or method is added to an interface (implementers and object literals must add it), an abstract member to a class, or an index signature | `breaking` |
| `member-added` | An optional interface member, or a class member | `additive` |
| `optionality` | A property becomes required (producers break) or optional (readers break) | `breaking` |
| `readonly` | A property becomes `readonly` | `breaking`; removing it: `compatible` |
| `property-type` | A mutable property's type changes (read and written, so it must be identical) | `breaking` when provably different, else `unknown` |
| `alias-widened` | An alias accepts more (a union gains a member): exhaustive checks over it may fail | `additive` |
| `alias-narrowed` | An alias accepts less | `breaking` |
| `abstract`, `static`, `protected` | A class becomes abstract, a member changes static-ness or becomes protected | `breaking` |
| `heritage` | A base or implemented type is removed; added: `additive` | `breaking` |

Not reproduced: structural comparison between two different object types,
generic instantiation, conditional/mapped/template-literal types, and overload
resolution beyond pairwise matching. Those all report `unknown`.

## Rust: the Cargo SemVer reference

cargo-semver-checks is a native two-revision tool, so Projections never installs
or invokes it. Instead, the comparator reproduces the rules from the
[Cargo SemVer reference](https://doc.rust-lang.org/cargo/reference/semver.html)
(the same specification cargo-semver-checks implements) using facts extracted
from rustdoc JSON. Rule names match the reference's section anchors.

Contract (`rust`):

<!-- prettier-ignore -->
| Fact | On | From rustdoc |
|---|---|---|
| `declaration` (`term`) | all | `module`, `struct`, `enum`, `union`, `variant`, `field`, `interface` (`trait`), `function`, `method` (`method`, `trait-method`), `associated-type`, `constant` (`constant`, `associated-const`), `variable` (`static`), `alias` (`type-alias`), `macro`, `implementation` (`impl`), `re-export`, `package` (`crate`) |
| `visibility` | all | `public`: the public API is what is `pub` and reachable |
| `nonExhaustive` | structs, enums, variants | `#[non_exhaustive]` |
| `hiddenMembers` | structs, unions, enums, variants | Has fields (or, for an enum, variants) outside the public API |
| `value` | constants, variants | The value expression; a variant's explicit discriminant |
| `type` | fields, constants, statics, aliases, impls | The type; an impl's implementing type |
| `signatures` | functions, methods | Parameter names and types, the return type, generic parameters |
| `typeParameters` | other items with generics | Bounds as `constraints` (a lifetime's outlives), a `const` parameter's `type`, the `default` |
| `abstract` | trait items | Has no default |
| `sealed`, `supertypes` | traits | Sealed (a supertrait outside the public API); the supertraits (`extends`) |
| `supertypes` | impls | The implemented trait (`implements`) |
| `constraints` | associated types | The bounds |
| `readonly` | statics | Not `static mut` |
| `source` | re-exports | The re-exported path |
| `native.shape` | structs, variants | `plain`, `tuple` or `unit` |
| `native.repr` | structs, enums | `repr` attributes |
| `native.where` | items with generics | Where clauses |
| `native.const`, `native.async`, `native.unsafe`, `native.abi` | functions | Function header; `abi` only when not `Rust` |
| `native.unsafe`, `native.dynCompatible` | traits | Unsafe to implement; usable as `dyn Trait` |
| `native.synthetic` | impls | An auto trait impl |

<!-- prettier-ignore -->
| Rule | Change | Level |
|---|---|---|
| `item-remove` | A public item, field, variant, method or trait impl is removed (including a lost auto trait such as `Send`) | `breaking` |
| `enum-fields-new` | A field is added to a variant of an exhaustive enum | `breaking` |
| `enum-variant-new` | A variant is added to an exhaustive enum | `breaking` |
| `struct-add-public-field-when-no-private` | A public field is added to an exhaustive struct with no private fields | `breaking` |
| `struct-add-private-field-when-public` | A struct with only public fields gains a private one | `breaking` |
| `trait-new-item-no-default` | An item without a default is added to an unsealed trait | `breaking` |
| `trait-new-default-item` | An item with a default is added to a trait | `additive` |
| `attr-adding-non-exhaustive` | `#[non_exhaustive]` is added | `breaking` |
| `fn-change-arity` | A function's parameter count changes | `breaking` |
| `parameter-renamed` | A parameter is renamed: Rust has no named arguments | `compatible` |
| `fn-safe-unsafe` | A function becomes `unsafe`; the reverse (`fn-unsafe-safe`) is `compatible` | `breaking` |
| `trait-item-default-removed` | A trait item loses its default | `breaking` |
| `trait-object-safety` | A trait stops being usable as `dyn Trait` | `breaking`; becoming usable as one: `additive` |
| `repr-*` | A `repr` changes | `breaking` |
| `const-fn-removed` | A `const fn` loses `const` | `breaking` |
| `type-changed` | A field, constant or static type, a parameter or return type changes without generics | `breaking`; with generics: `unknown` (`fn-generalize-compatible` and its relatives can't be decided from text) |
| `constant-value` | A constant's value changes: it compiles unless used in a type, such as an array length | `unknown` |
| `generic-new-default` | A generic parameter is added to a type with a default | `compatible`; without one (`generic-new-no-default`): `breaking` |
| `fn-generic-new` | A generic parameter is added to a function | `unknown`: the Cargo reference calls it possibly breaking (callers that name the parameters fail) |
| `item-new` | Any other public item is added | `additive` |

Not reproduced: tightening or loosening generic bounds (reported as `unknown`),
type layout beyond `repr`, and Cargo features.

## Go: apidiff's rules

Because apidiff compares two package export data sets natively, a comparator
can't invoke it. The Go extractor's helper relies strictly on the standard
library's `go/types` (never downloading `golang.org/x/exp`), and the comparator
reproduces apidiff's documented rules
([README](https://github.com/golang/exp/blob/master/apidiff/README.md)), which
follow the Go 1 compatibility guarantee.

Contract (`go`):

<!-- prettier-ignore -->
| Fact | On | From `go/types` |
|---|---|---|
| `declaration` (`term`) | all | `constant` (`const`), `variable` (`var`), `function` (`func`), `method`, `field`, `package`; types (`type`): `struct`, `interface`, `alias`, or `type` for other defined types |
| `visibility` | all | `public`: the API is what is exported |
| `type` | consts, vars, funcs, methods, fields, aliases | The type, package-qualified relative to the module (a function's without parameter names, the predeclared `any` written as the empty interface it stands for); an alias's aliased type |
| `value` | consts | The exact constant value |
| `underlying` | defined types other than structs and interfaces | The underlying type |
| `typeParameters` | generic types | Each name and its constraint |
| `sealed` | interfaces | Has an unexported method (only embedding can implement it) |
| `abstract` | interface methods | Implementers must provide it |
| `supertypes` | types | Exported interfaces of the same package that the type (value or pointer) implements (`implements`) |
| `native.underlying` | defined types other than structs and interfaces | The underlying kind (`int64`, `chan`, `slice`, …) |
| `native.numeric`, `native.channel` | numeric and channel types | `{family, size32, size64}`; `{dir, elem}` |
| `native.comparable` | types | Values can be compared with `==` |
| `native.receiver` | methods | `value` (in both method sets) or `pointer` (pointer method set only) |
| `native.promoted`, `native.embedded` | methods, fields | Selectable through an embedded field; an embedded field |

<!-- prettier-ignore -->
| Rule | Change | Level |
|---|---|---|
| `removed` | An exported name, method or selectable field is removed | `breaking` |
| `kind` | A name denotes a different kind of object (a function may become a variable) | `breaking` |
| `type` | A const, var, func, method or field type changes | `breaking` |
| `value` | A constant's value changes | `breaking` |
| `interface-method-added` | A method is added to an interface without an unexported method | `breaking`; with one: `additive` |
| `method-set` | A method moves from the value to the pointer method set | `breaking`; the reverse: `additive` |
| `comparable` | A struct stops being comparable | `breaking` |
| `numeric` | A numeric type changes family or shrinks | `breaking`; grows within its family: `compatible` |
| `channel` | A channel loses its element type or gains a direction | `breaking`; loses a direction: `compatible` |
| `underlying` | Another underlying type change | `breaking` |
| `implements` | A type stops implementing an exported interface | `breaking` |
| `added` | An exported name, field or method is added | `additive` |

Not reproduced: tracking renamed unexported types (apidiff accepts `var V u1`
becoming `var V u2`, while the comparator reports a type change) and
module-level comparisons when packages are renamed relative to the module root.
Packages under `internal/`, `main` packages and directories of only `_test.go`
files (in-package or external `x_test` tests) aren't importable, so they aren't
part of the API.

## GraphQL: graphql-js's rules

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

## MCP: calls by name

An MCP server's surface has no official compatibility rules, and no compiler to
reproduce. A client lists the server's tools, prompts and resources and calls
them by name, passing a tool's inputs and a prompt's arguments as a JSON object,
so the rules are the shared ones plus how such a call fails: parameters are
compared by name, never by position, and their JSON Schema types by
assignability over their constituents, as TypeScript's rules compare them (an
integer is a number, and a literal its primitive). The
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
| `input-schema`, `output-schema` | A schema's shape changes in a way no rule above explains (a keyword such as `additionalProperties`) | `unknown` |
| `mime-type` | A resource's MIME type changes | `unknown` |
| `annotations` | A tool's annotations change | `compatible` |
| `title`, `name`, `description`, `documentation` | Its title, a resource's name, its description, or only its inputs' descriptions change | `compatible` |

A description is what a client's model reads to choose a tool, so its change is
compatible but never invisible: the renderer shows it as a word diff.

## Renderer

When `metadata.compatibility` is present, the `api` renderer surfaces it in four
ways:

- **Summary bar:** shows each nonzero level with its glyph and label, breaking
  first (`⚠ 2 breaking changes · ⊕ 5 additive changes · = 1 compatible change`).
  Clicking a count filters to those changes, hovering shows the rules that
  fired, and any top-level notices appear above the declarations.
- **Row badges and reasons:** each changed declaration's footer displays
  `⚠ Breaking`, `⊕ Additive`, `= Compatible`, or `? Unknown` after its change
  status, with the reason in its tooltip and (in diff view) on a dedicated line
  beneath the signature. Levels fade alongside change emphasis without adding
  extra diff colors.
- **Ordering:** breaking declarations sort to the top of the diff, followed by
  the rest in ID order.
- **Filtering:** a **Breaking only** toggle narrows the list to breaking
  changes.

When no classification is present (such as with the default comparator), the
renderer renders ordinary rows with no extra chrome.

## Testing

- Each ecosystem's comparator rules are unit-tested on small before/after
  declarations across both comparator runtimes.
- Every extractor's native test runs the real toolchain on a before/after
  project and asserts the comparator's classification on every change; those
  same projects drive the `api` renderer's Compatibility scenarios.
- Where the official tool can run locally, native tests cross-check our results
  against it on the exact same pair:
  - cargo-semver-checks (0.51.0, when installed, checked as a minor release)
    emits 7 lints, and every item it flags is classified `breaking` here.
  - apidiff (pinned in `packages/cli/tests/native_tools/go.rs`, invoked via
    `go run` when `PROJECTIONS_APIDIFF=1` is set) flags the exact same 8
    `breaking` changes as incompatible and the other 4 as compatible.
  - ApiCompat (`Microsoft.DotNet.ApiCompat.Tool` 10.0.403, installed to a
    scratch tool path when `PROJECTIONS_APICOMPAT=1` is set, with the two opt-in
    rules enabled) matches every `breaking` classification except two: a
    constant's value (which is outside ApiCompat's scope) and an enum member's
    value (CP0011, which is documented but not emitted by this version).
