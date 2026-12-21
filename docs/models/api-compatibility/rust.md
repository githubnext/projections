# Rust: the Cargo SemVer reference

This page is part of [API compatibility](../api-compatibility.md): the rules for
one ecosystem.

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
