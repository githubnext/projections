// The Prisma 5–7 reader's options: the definition's `inputs`, as JSON Schema written with TypeBox, parsed once before the
// build. The reader and its stages (./library.ts) take them parsed, so they don't load TypeBox themselves.
import {OptionsError, parseOptions} from '@githubnext/projections-sdk/extractor/options'
import {Type, type Static} from 'typebox'
import type {SchemaRequest} from './read.ts'

/** The Prisma 5–7 reader's options, the definition's `inputs`, as JSON Schema (TypeBox). */
export const SCHEMA_OPTIONS = Type.Object(
  {
    /** A schema file, or a folder of them; otherwise every `.prisma` file. */
    schema: Type.Optional(Type.String({minLength: 1, description: 'Prisma schema file or folder; otherwise every .prisma file'})),
    /** Several schema files or folders, read together. */
    schemas: Type.Optional(
      Type.Array(Type.String({minLength: 1}), {minItems: 1, description: 'Several schema files or folders, read together'}),
    ),
    /** A pre-exported `database/v0` extraction to read instead of the schema. */
    snapshot: Type.Optional(Type.String({minLength: 1, description: 'A pre-exported database/v0 extraction to read instead'})),
  },
  {additionalProperties: false},
)

/** The Prisma 5–7 reader's options, read. */
export type SchemaOptions = Static<typeof SCHEMA_OPTIONS>

/** The definition's options, parsed once against `SCHEMA_OPTIONS`; an `OptionsError` names each problem. */
export function schemaOptions(request: SchemaRequest): SchemaOptions {
  const options = parseOptions(SCHEMA_OPTIONS, request.inputs)
  if (options.snapshot !== undefined) {
    const named = (['schema', 'schemas'] as const).filter(name => options[name] !== undefined)
    if (named.length) {
      throw new OptionsError(named.map(name => ({path: `inputs.${name}`, message: 'is an alternative to inputs.snapshot: name one'})))
    }
  }
  return options
}
