# Go: apidiff's rules

This page is part of [API compatibility](../api-compatibility.md): the rules for
one ecosystem.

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
