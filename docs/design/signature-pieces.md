# Signature pieces

Status: **proposed**
([0047](../../.decisions/0047-signature-pieces-from-extractors.md)).

The `api` renderer diffs a declaration's signature parameter by parameter: an
added or removed parameter is marked whole, a changed one only where it changed,
a moved one as moved, and the separators between them never on their own. To do
that it needs to know where each parameter is written in `data.signature`. Until
now it found out by splitting the text with rules for every language's syntax
(brackets, strings, Rust lifetimes, Python's `self`, `*` and `/`, PHP's `$`,
.NET's type-before-name). Those rules duplicate what the extractor knew when it
wrote the text, and every language it doesn't handle, or handles wrongly, falls
back to a token diff.

This note moves that knowledge to where it already is: the extractor writes the
signature as ordered **pieces**, and the renderer reads them. Nothing parses the
display string.

## The field

`data.signaturePieces` on `api/v0` declaration entities, optional:

```jsonc
"signature": "def post(self, amount: Amount, *, memo: str = ...) -> None",
"signaturePieces": [
  {"text": "def post(", "role": "code", "signature": 0},
  {"text": "self", "role": "receiver", "signature": 0},
  {"text": ", ", "role": "separator", "signature": 0},
  {"text": "amount: Amount", "role": "parameter", "signature": 0, "parameter": 0},
  {"text": ", ", "role": "separator", "signature": 0},
  {"text": "*", "role": "marker", "signature": 0},
  {"text": ", ", "role": "separator", "signature": 0},
  {"text": "memo: str = ...", "role": "parameter", "signature": 0, "parameter": 1},
  {"text": ") -> None", "role": "code", "signature": 0}
]
```

Each piece is a record (`signaturePiece`):

| Field       | Type             | Meaning                                                                                                                                                                                                                                                                                                                                                                                                                       |
| ----------- | ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `text`      | string, required | The piece's text. The pieces' texts, joined in order, are exactly `data.signature`.                                                                                                                                                                                                                                                                                                                                           |
| `role`      | enum, required   | `code`: anything that isn't one of the others (keywords, the name, generics, brackets, the return type). `parameter`: one parameter as written. `receiver`: an item of the parameter list the contract leaves out (Python's `self` and `cls`, TypeScript's `this: T`). `marker`: an item that is syntax, not a parameter (Python's `*` and `/`). `separator`: what separates two items of a parameter list, or two overloads. |
| `signature` | nonnegative      | Which entry of `contract.signatures` the piece belongs to. Absent on a separator between overloads, and on every piece of a declaration without `contract.signatures`.                                                                                                                                                                                                                                                        |
| `parameter` | nonnegative      | With `role: parameter` only: its index in that signature's `parameters`. A destructured parameter (`{a, b}: Options`) is one `parameter` piece, linked to the name the extractor made up for it (`__0`); Rust's `&mut self` is the piece for the contract's `self`.                                                                                                                                                           |

Rules a valid list keeps, which the SDK builders guarantee and the Engine
checks:

1. The texts join to `data.signature`, byte for byte.
2. Each `parameter` index exists in its signature, and every parameter of every
   signature has exactly one piece: pieces neither add nor drop parameters. This
   holds whatever order the contract lists them in (GraphQL's are sorted by
   name; the pieces stay in written order).
3. Each signature's pieces are one contiguous run, in `contract.signatures`
   order, with only overload separators between runs.

Overloads: a declaration whose `data.signature` joins several overloads (Python
by line, TypeScript by `; `) has one run of pieces per overload, and a
`separator` piece without `signature` between two runs. That replaces the
renderer's text splitting of overloads where pieces exist.

Return types and generic parameters are `code` in this version. A later version
can add roles for them (`typeParameter`, `returns`) with their own indices,
additively.

### Relation to `data.signature`

`signature` stays required and is unchanged: it is still the declaration as the
extractor renders it, and every consumer that doesn't read pieces shows it as
before. Pieces are a segmentation of that exact string, never a second
rendering. A consumer that wants the text joins nothing: it reads `signature`.

### Relation to `contract.printed`

Independent. `printed` is the language toolchain's own print, for fidelity
([0043](../../.decisions/0043-public-api-fidelity.md)): `api-compatibility`
classifies a change only it shows as `unknown`, and the renderer shows it as its
own text. Pieces segment the extractor's rendering, `signature`, and never
`printed`. Neither is derived from the other.

### Not in `contract`

`contract` holds compatibility facts, and its record is closed. Pieces there
would make a formatting change a change of the `signatures` fact, which
`api-compatibility` reads as
`Its contract changed (signatures) in a way the rules don't classify`, and
today's Engine rejects an unknown contract field.

### Change detection

Pieces are presentation: they follow from `signature` and from how the extractor
tags it. A change to a declaration always shows in `signature` or `contract`, so
the Engine ignores `signaturePieces` when it decides whether a declaration
changed, on one side or both. Otherwise an artifact written before an extractor
emitted pieces would make every callable in a comparison modified, and an
extractor that tags `self` differently in a new version would too. As with
`printed`, readers go first: the Engine that ignores the field is released
before any built-in writes it.

## The renderer

- Where both revisions' declarations have valid pieces, the merge is #1360's,
  with the located spans replaced by pieces: parameters matched by name (and a
  rename in place by position and type), each kept one token-diffed inside, each
  only one side has added or removed whole, a reorder as a move, separators
  quiet, receivers and markers as content. Overloads pair by their runs.
- Otherwise (Go, OpenAPI, routes, an artifact from before pieces, or pieces that
  fail the rules), the token diff, with the separator rule. It never splits the
  text into parameters.
- `parameters.ts`, `parameter-groups.ts` and the parameter part of
  `single-quotes.ts` are deleted. The token diff keeps only its separator rule
  (a `,`, `;` or `|` beside a change stays plain).

## The SDKs

Each SDK an API extractor writes through gets a small builder that writes the
pieces and the signature together, so rule 1 holds by construction and rules 2
and 3 are checked when it finishes: the Rust extractor SDK (PHP, Rust, GraphQL,
MCP, Swift), the TypeScript SDK (TypeScript) and the .NET SDK (.NET). The Python
helper writes JSON for the Rust extractor and gets the same few lines in Python.

## Which extractors can fill it

| Extractor                                          | How `signature` is written today                                                                    | Pieces                                                                                                                                                                                                 |
| -------------------------------------------------- | --------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `python-public-api` (helper in `python-api`)       | Assembled per parameter: `written()`, `parameter_list()` with `/` and `*`, overloads joined by line | Exact, easy. `self`/`cls` are receivers; `*` and `/` markers; `*args`/`**kwargs` parameters.                                                                                                           |
| `php-public-api` (`php-api`)                       | Assembled per parameter (`callable_text`, `parameter_text`)                                         | Exact, easy. Promotion modifiers, `&` and `...` stay inside the parameter piece.                                                                                                                       |
| `mcp-server` (`mcp`)                               | Built from the same parameter vector as the contract                                                | Exact, easy.                                                                                                                                                                                           |
| `graphql-schema` (`graphql`)                       | Arguments printed in source order; contract sorted by name                                          | Exact, easy: each piece links to its argument's sorted index by name.                                                                                                                                  |
| `rust-public-api` (`rust-api`)                     | Assembled per input from rustdoc JSON                                                               | Exact, easy to medium: `self`, `&self`, `&mut self` are the piece for the contract's `self`; patterns and lifetimes stay inside their piece.                                                           |
| `typescript-public-api`                            | Assembled per parameter (`text.ts`), overloads joined by `; `                                       | Exact, medium: `this:` parameters are receivers; destructured patterns link to the checker's name; indexers' `[key: K]` is the `key` parameter. Needs the text and contract loops aligned.             |
| `swift-public-api` (`swift-api`)                   | Symbol-graph `declarationFragments` concatenated                                                    | Exact, medium: typed fragments (`externalParam`, `internalParam`) plus the extractor's own scanner give each parameter's span; merged constrained-extension declarations need one run per declaration. |
| `dotnet-public-api` (`dotnet-support`)             | Roslyn `ToDisplayString` of the whole member                                                        | Exact, medium: Roslyn's `ToDisplayParts` with the same format joins to the same text and types each part; the helper groups them per parameter and checks the join, writing no pieces if it differs.   |
| `go-public-api`                                    | `types.ObjectString`; no `contract.signatures`                                                      | Not now: nothing to link to. Adding `contract.signatures` and pieces from `go/types` is its own change.                                                                                                |
| `openapi-spec`                                     | Assembled, `op(limit) → 200: Pet[]`; no contract                                                    | Not now: no contract parameters.                                                                                                                                                                       |
| Route extractors (Rails, Laravel, Phoenix, NestJS) | Assembled; no parameter list                                                                        | Not applicable.                                                                                                                                                                                        |

Every extractor that fills it does so in its own code, where the language's
syntax already lives ([0043](../../.decisions/0043-public-api-fidelity.md) keeps
syntax in the extractors), as a named public stage or a function of its library,
so a team that renders signatures its own way can write its own pieces
([0021](../../.decisions/0021-built-ins-from-public-parts.md)).

## Order of work

1. The schema field, the Engine (typed data rule, the three rules, ignored in
   change detection), the SDK builders, this note and the decision record; the
   renderer reading pieces, rebuilt from #1360. The hand-written
   `parameter-changes` fixture carries pieces.
2. A release, so readers precede writers.
3. Extractors in batches, each regenerating its renderer fixtures: GraphQL, MCP
   and Rust; PHP; Swift and .NET; Python after the open Python pull requests
   that touch its helper; TypeScript after the open TypeScript pull requests
   that touch `text.ts`, `declaration.ts` and `members.ts`.
