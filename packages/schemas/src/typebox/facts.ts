// Facts: what a gatherer (a helper that loads an application in its own process, or a Rust core) collects for a
// library to read and compose passes over. The envelope is the published `facts/v0.json`; each kind of fact has its own
// schema, `facts/<kind>/v0.json`, and changes on its own: additively within a kind, a breaking change minting a new kind
// (docs/contracts/facts.md).
import Type, {type TProperties} from 'typebox'
import {maxPathLength} from '../constants.js'
import {NonEmpty} from './documents.js'
import {annotated, Closed, define} from './support.js'

/** A fact's kind: lowercase words, namespaced by the library that reads it (`efcore.entity`, `source.location`). */
export const FactKind = define(
  'facts',
  'kind',
  Type.String({
    pattern: '^[a-z][a-z0-9-]*(?:\\.[a-z][a-z0-9-]*)+$',
    description:
      "The fact's kind, namespaced by the library that reads it (`efcore.entity`), or shared (`source.location`). A breaking change to a kind mints a new one (`efcore.entity.v2`).",
  }),
)

/** A fact's ID, which other facts refer to it by. */
export const FactId = define(
  'facts',
  'id',
  Type.String({minLength: 1, description: 'Identifies the fact, unique in its document: other facts refer to it by this ID.'}),
)

/** A fact as the envelope holds it: its kind and ID, beside the kind's own fields. */
export const FactSchema = define(
  'facts',
  'fact',
  Type.Object(
    {kind: FactKind, id: Type.Optional(FactId)},
    {
      description:
        "A fact: its kind, its ID when other facts refer to it, and the kind's own fields (`facts/<kind>/v0.json`). Facts refer to each other by ID, never by nesting. A reader skips kinds and keeps fields it doesn't know.",
    },
  ),
)

/** The JSON Schema of a facts document, the root of the published `facts/v0.json`. */
export const FactsSchema = define(
  'facts',
  undefined,
  Closed(
    {
      factsVersion: Type.Literal(0, {
        description: "The facts envelope's version. Adding, changing or retiring a kind never changes it.",
      }),
      gatherer: Closed(
        {
          name: annotated(NonEmpty, {description: 'The name of the program that gathered the facts, such as `dotnet-helper`.'}),
          version: annotated(NonEmpty, {description: "The gatherer's version: the Projections release it shipped in."}),
        },
        {description: 'What gathered the facts.'},
      ),
      facts: Type.Array(FactSchema, {
        description:
          "Every fact, flat, in a stable order: by kind, then ID, then each fact's canonical JSON, so the same revision gives the same bytes.",
      }),
    },
    {description: 'The facts a gatherer collected about one revision, for a library to read.'},
  ),
)

/** How much a kind promises: a stable one changes only additively, and an experimental one may change in any release. */
export type FactStability = 'stable' | 'experimental'

/** A kind's schema: its fields beside `kind` and, when other facts refer to it, `id`. Unknown fields are allowed. */
export function factKind(kind: string, options: {description: string; stability: FactStability; id: boolean}, properties: TProperties) {
  return define(
    `facts/${kind}`,
    undefined,
    Type.Object(
      {
        kind: Type.Literal(kind, {description: "The fact's kind."}),
        ...(options.id ? {id: FactId} : {}),
        ...properties,
      },
      {description: options.description, ...(options.stability === 'experimental' ? {stability: 'experimental'} : {})},
    ),
  )
}

/** `source.location`: where a fact's subject is written, shared by every library. */
export const SourceLocationSchema = factKind(
  'source.location',
  {
    description: 'Where the subject of another fact is written: a file of the revision and, when known, a line and column.',
    stability: 'experimental',
    id: false,
  },
  {
    of: annotated(FactId, {description: 'The ID of the fact it locates.'}),
    path: Type.String({
      minLength: 1,
      maxLength: maxPathLength,
      description: 'The file, relative to the project, `/`-separated.',
    }),
    line: Type.Optional(Type.Integer({minimum: 1, description: 'The line, from 1.'})),
    column: Type.Optional(Type.Integer({minimum: 1, description: 'The column, from 1.'})),
  },
)

/** Every published facts document: the envelope, then each kind's schema. */
export const factsSchemaDocuments = [
  {name: 'facts', title: 'Projections facts', schema: FactsSchema},
  {name: 'facts/source.location', title: 'Projections fact: source.location', schema: SourceLocationSchema},
]
