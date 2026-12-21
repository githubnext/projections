# Rendered signatures

Status: **proposed**
([0047](../../.decisions/0047-rendered-signatures-on-the-contract.md)).

The `api` renderer diffs a declaration's signature parameter by parameter: an
added or removed parameter is marked whole, a changed one only where it changed,
a moved one as moved, and the separators between them never on their own. To do
that it needs to know where each parameter is written in `data.signature`. Until
now it found out by splitting the text with rules for every language's syntax
(brackets, strings, Rust lifetimes, Python's `self`, `*` and `/`, PHP's `$`,
.NET's type-before-name). Those rules duplicate what the extractor knew when it
wrote the text, and every language they miss falls back to a token diff.

This note moves that knowledge to where it already is. Each normalized item in
`contract.signatures` carries its idiomatic text beside its normalized facts,
under `rendered`: a parameter how it is written, a signature what is written
around its parameters. The renderer reads them. Nothing parses the display
string, and the normalized facts stay what compatibility rules read.

## The shape

`rendered`, an optional record, on two of `contract.signatures`' records:

```jsonc
"signature": "def post(self, amount: Amount, *, memo: str = ...) -> None",
"contract": {
  "signatures": [{
    "rendered": {"head": "def post(", "receiver": "self", "tail": ") -> None"},
    "parameters": [
      {"name": "amount", "type": {"text": "Amount"}, …, "rendered": {"lead": ", ", "text": "amount: Amount"}},
      {"name": "memo", "type": {"text": "str"}, …, "rendered": {"lead": ", *, ", "text": "memo: str = ..."}}
    ],
    "returns": {"text": "None"}
  }]
}
```

**`parameter.rendered`** (`renderedParameter`):

| Field      | Type             | Meaning                                                                                                                                                                                                                                |
| ---------- | ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `text`     | string, required | The parameter as written: `amount: Amount`, a destructured `{a, b}: Options` (the parameter the extractor names `__0`), Rust's `&mut self` (the contract's `self`), PHP's `private string $separator = ','`.                           |
| `lead`     | string           | What is written between the item before it (the receiver, or the parameter before it as written) and its `text`: the separator, and any syntax that isn't a parameter, such as Python's `*` and `/` (`, *, `). Absent when nothing is. |
| `position` | nonnegative      | Its place among the signature's parameters as written, when the contract lists them in another order (GraphQL sorts its arguments by name). Absent when it is its index in `parameters`.                                               |

**`signature.rendered`** (`renderedSignature`):

| Field      | Type             | Meaning                                                                                                                                                                                                            |
| ---------- | ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `head`     | string, required | What is written before its first item: modifiers, the name, generics, the opening bracket (`def post(`, `public Receipt Client.Pay(`).                                                                             |
| `receiver` | string           | A receiver written as the list's first item that the contract leaves out of `parameters`: Python's `self` and `cls`, TypeScript's `this: T`. The first parameter's `lead` then starts with the separator after it. |
| `tail`     | string, required | What is written after its last item: the closing bracket, the return type, a trailing `/` (`, /) -> T`), a Rust `;` or ` { … }`.                                                                                   |
| `lead`     | string           | What separates it from the overload before it when `data.signature` joins several (`; `, a line break). Absent on the first.                                                                                       |

**The rule.** When `rendered` is present, it is on every signature and every
parameter of the declaration, and `data.signature` is exactly, byte for byte,
the concatenation over `contract.signatures` in order of: the signature's
`lead`, `head`, `receiver`, then each parameter's `lead` and `text` in written
order, then `tail`. Every parameter appears once, so the rendered text can't add
or drop one. The Engine checks the rule; the SDK builders make it hold by
construction.

Return types and generic parameters stay in `head` and `tail`. A later version
can give `returns` and `typeParameters` a `rendered` of their own, additively.

### Where the non-parameter parts live, and why

- **The receiver** is a field of the signature, not text in a parameter's `lead`
  or in `head`: it is written whether or not there are parameters, so in a
  `lead` it would move between fields when the first parameter is added
  (`def close(self)` gaining `timeout`), and in `head` the separator after it
  would come and go with it. As its own field it is the same text before and
  after.
- **Separators lead**, each written before the parameter it introduces, so a
  parameter appended at the end brings its own `, ` and leaves the one before it
  untouched; the renderer reassigns a separator at the list's start or end as
  #1360 does. A marker (`*`, `/`) sits in the `lead` of the parameter after it,
  or in `tail` when none follows: it is syntax between two parameters, and the
  renderer diffs a `lead` as text, so an added `*` is still marked while its
  commas stay plain.
- **Destructured patterns** are the parameter's `text`: they are the parameter,
  linked to its made-up name by being on that item.
- **The text before and after the list** is the signature's `head` and `tail`,
  and what joins overloads is each signature's `lead`.

Rejected for these parts:

- One `rendered` string per signature with each parameter's `text` inside it:
  the renderer would have to find each parameter in it again, and two parameters
  written alike can't be told apart.
- Character offsets into `data.signature`: they drift silently from the text.
- Receivers and markers as extra entries of `parameters`: those entries are the
  facts compatibility rules count and position.
- Markers as a parameter fact (`kind: keyword-only`) that the renderer turns
  into `*` and `/`: that is syntax in the renderer, which this design removes.
- A separate list of pieces beside the contract (this note's first draft): the
  owner wants the idiomatic text alongside the normalized item it renders.

### Relation to `data.signature` and `contract.printed`

`data.signature` stays required and unchanged: the declaration as the extractor
renders it, which every consumer that doesn't read `rendered` shows as before.
`rendered` is that same text, split along the normalized items, never a second
rendering.

`printed` is the language toolchain's own print, kept for fidelity
([0043](../../.decisions/0043-public-api-fidelity.md)): a change only it shows
is classified `unknown`, so it **is** a compatibility fact. `rendered` is the
extractor's text, and **is not** one. They are independent, and neither is
derived from the other. The names differ on purpose: printed by the toolchain,
rendered by us.

### Presentation, never an API change

`rendered` follows from `data.signature` and from how the extractor splits it.
Any real change to a declaration shows in `signature` or in the normalized
facts, so a change only `rendered` shows (an extractor that starts writing it,
or splits `self` differently) is never a change:

- **Engine change detection** compares content with every `rendered` removed
  from `contract.signatures[*]` and `contract.signatures[*].parameters[*]`, on
  both sides. This is a second list beside `ONE_SIDED` in
  `packages/engine/src/volatility/assess.rs`: `PRESENTATION`, stripped before
  comparing rather than skipped by key, because the paths run through arrays.
- **api-compatibility**: `facts()` returns the contract with `rendered` removed,
  so `changedFacts` never names `signatures` for it, and the per-parameter rules
  already read named fields only.
- **The renderer's** contract change list compares signatures without
  `rendered`, so a `rendered` difference is never listed as a changed fact.

### Schema and Engine mechanics, and readers first

`contract` is a closed record: the Engine rejects a field its data rules don't
name, and today's `parameter` and `signature` records name no `rendered`. So an
extraction carrying it fails validation in every Engine released before the
rules learn it, which includes the hosted site and the VS Code extension until
they update. That makes the order strict:

1. **Readers**: the schema (`packages/schemas/src/api-contract.ts`, the
   generated `v0.json` and SDK types), the Engine's data rules
   (`packages/engine/src/data_rules/api.rs`) with the join rule above, change
   detection ignoring `rendered`, `api-compatibility` ignoring it, and the
   renderer reading it. Released.
2. **Writers**, only after that release: the SDK builders and the extractors.

The join rule is validation, like any other data rule: a declaration whose
`rendered` doesn't join to its `signature`, is on some items and not others, or
has a `position` that repeats or skips is invalid, and the extraction fails
naming the declaration, as a malformed contract does today. A renderer that
meets one anyway (an artifact from a build that skipped validation) ignores
`rendered` and diffs the text.

## The renderer

- Where both revisions' declarations have `rendered`, the merge is #1360's, fed
  by the fields instead of located spans: parameters matched by name (and a
  rename in place by position and type), each kept one token-diffed inside its
  `text`, each only one side has added or removed whole with its `lead`, a
  reorder as a move, separators in a `lead` quiet, the receiver and markers as
  content. Overloads pair as now, each signature's `rendered` assembled on its
  own.
- Otherwise (Go, OpenAPI, routes, an artifact from before `rendered`): the token
  diff, with the separator rule. It never splits the text into parameters.
- `parameters.ts`, `parameter-groups.ts` and the parameter part of
  `single-quotes.ts` are deleted.

## The SDKs

Each SDK an API extractor writes through gets a small builder that takes the
head, receiver, each parameter's lead and text, and the tail, and returns both
`data.signature` and the `rendered` fields, so the join holds by construction:
the Rust extractor SDK (PHP, Rust, GraphQL, MCP, Swift), the TypeScript SDK
(TypeScript) and the .NET SDK (.NET). The Python helper writes JSON for the Rust
extractor and gets the same few lines in Python.

## Which extractors can fill it

| Extractor                                          | How `signature` is written today                                                                    | `rendered`                                                                                                                                                                                               |
| -------------------------------------------------- | --------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `python-public-api` (helper in `python-api`)       | Assembled per parameter: `written()`, `parameter_list()` with `/` and `*`, overloads joined by line | Exact, easy. `self`/`cls` are receivers; `*` and `/` go in leads or the tail; `*args`/`**kwargs` are parameters.                                                                                         |
| `php-public-api` (`php-api`)                       | Assembled per parameter (`callable_text`, `parameter_text`)                                         | Exact, easy. Promotion modifiers, `&` and `...` stay in the parameter's `text`.                                                                                                                          |
| `mcp-server` (`mcp`)                               | Built from the same parameter vector as the contract                                                | Exact, easy.                                                                                                                                                                                             |
| `graphql-schema` (`graphql`)                       | Arguments printed in source order; contract sorted by name                                          | Exact, easy, with `position` on each argument.                                                                                                                                                           |
| `rust-public-api` (`rust-api`)                     | Assembled per input from rustdoc JSON                                                               | Exact, easy to medium: `self`, `&self`, `&mut self` are the `text` of the contract's `self`; patterns and lifetimes stay in their `text`.                                                                |
| `typescript-public-api`                            | Assembled per parameter (`text.ts`), overloads joined by `; `                                       | Exact, medium: `this:` is the receiver; destructured patterns are their parameter's `text`; an indexer's `[key: K]` is the `key` parameter. Needs the text and contract loops aligned.                   |
| `swift-public-api` (`swift-api`)                   | Symbol-graph `declarationFragments` concatenated                                                    | Exact, medium: typed fragments (`externalParam`, `internalParam`) and the extractor's own scanner give each parameter's span; merged constrained-extension declarations are one signature each.          |
| `dotnet-public-api` (`dotnet-support`)             | Roslyn `ToDisplayString` of the whole member                                                        | Exact, medium: Roslyn's `ToDisplayParts` with the same format joins to the same text and types each part; the helper groups them per parameter and checks the join, writing no `rendered` if it differs. |
| `go-public-api`                                    | `types.ObjectString`; no `contract.signatures`                                                      | Not now: nothing to put it on. Adding `contract.signatures` is its own change.                                                                                                                           |
| `openapi-spec`                                     | Assembled, `op(limit) → 200: Pet[]`; no contract                                                    | Not now: no contract.                                                                                                                                                                                    |
| Route extractors (Rails, Laravel, Phoenix, NestJS) | Assembled; no parameter list                                                                        | Not applicable.                                                                                                                                                                                          |

Every extractor that fills it does so in its own code, where the language's
syntax already lives ([0043](../../.decisions/0043-public-api-fidelity.md) keeps
syntax in the extractors), as a function of its library, so a team that renders
signatures its own way can write its own
([0021](../../.decisions/0021-built-ins-from-public-parts.md)).

## Order of work

1. Readers: the schema, the Engine (data rules with the join rule, change
   detection ignoring `rendered`), `api-compatibility` ignoring it, the renderer
   reading it (rebuilt from #1360), this note and the decision record. The
   hand-written `parameter-changes` fixture carries `rendered`.
2. A release.
3. Writers: the SDK builders, then extractors in batches, each regenerating its
   renderer fixtures: GraphQL, MCP and Rust; PHP; Swift and .NET; Python after
   the open Python pull requests that touch its helper; TypeScript after the
   open TypeScript pull requests that touch `text.ts`, `declaration.ts` and
   `members.ts`.
