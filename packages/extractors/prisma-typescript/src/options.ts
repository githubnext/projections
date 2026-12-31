// The contract reader's options: the definition's `inputs`, as JSON Schema written with TypeBox, parsed once before the
// build. The readers and stages (./library.ts) take them parsed, so they don't load TypeBox themselves.
import {OptionsError, parseOptions} from '@githubnext/projections-sdk/extractor/options'
import {Type, type Static} from 'typebox'
import type {ContractRequest} from './read.ts'

/** The contract reader's options, the definition's `inputs`, as JSON Schema (TypeBox). */
export const CONTRACT_OPTIONS = Type.Object(
  {
    /** The committed contract to read; otherwise the revision's one `contract.json` that Prisma emitted. */
    contract: Type.Optional(Type.String({minLength: 1, description: 'The committed contract.json to read'})),
    /** Emit the contract with the project's Prisma 8 instead of reading a committed one. Needs `--trust`. */
    emit: Type.Optional(Type.Boolean({description: "Emit the contract with the project's own Prisma 8; needs --trust"})),
    /** The Prisma config to emit with; otherwise Prisma's own default, `prisma.config.ts`. */
    config: Type.Optional(Type.String({minLength: 1, description: 'With emit, the Prisma config to emit with'})),
    /** `all`: name the default database schema in IDs too (`table:public/User`); otherwise it's left out. */
    namespaces: Type.Optional(
      Type.Union([Type.Literal('all'), Type.Literal('named')], {description: 'Whether IDs name the default database schema'}),
    ),
    /** A pre-exported `database/v0` extraction to read instead of a contract. */
    snapshot: Type.Optional(Type.String({minLength: 1, description: 'A pre-exported database/v0 extraction to read instead'})),
  },
  {additionalProperties: false},
)

/** The definition's inputs, read. */
export type Options = Static<typeof CONTRACT_OPTIONS>

/** The inputs that choose what to read: one of them at most. */
const SOURCES = ['contract', 'emit', 'snapshot'] as const

/** The definition's options, parsed once against `CONTRACT_OPTIONS`; an `OptionsError` names each problem. */
export function contractOptions(request: ContractRequest): Options {
  const options = parseOptions(CONTRACT_OPTIONS, request.inputs)
  const given = SOURCES.filter(name => options[name] !== undefined && options[name] !== false)
  if (given.length > 1) {
    const [first, ...rest] = given
    throw new OptionsError(rest.map(name => ({path: `inputs.${name}`, message: `is an alternative to inputs.${first}: name one`})))
  }
  return options
}
