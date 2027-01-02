// What every CLI document shares: its kind and version, and the failure reports and diagnostics several carry.
import Type, {type TProperties, type TSchema} from 'typebox'
import {Closed, define} from './support.js'
import {type StructuredMessage, wordsSchema} from './words.js'

/** A non-negative safe integer. */
export const Count = Type.Integer({minimum: 0, maximum: Number.MAX_SAFE_INTEGER})
/** `schema`, or `null`. */
export const Nullable = <T extends TSchema>(schema: T, options: {description?: string} = {}) => Type.Union([schema, Type.Null()], options)
/** A `sha256:` digest. */
export const Sha256Digest = Type.String({pattern: '^sha256:[0-9a-f]{64}$'})
/** A value the CLI passes through from another component without shaping it here. */
export const Passed = (description: string) => Type.Unknown({description})

/** A CLI document's kind and version: `format` names it, and `version`, its major version, is 0. */
export function Document<F extends string, P extends TProperties>(format: F, properties: P, options: {description: string}) {
  return VersionedDocument(format, 0, properties, options)
}

/** A CLI document of a later major version: `format` names it, and `version` is that version, exactly. */
export function VersionedDocument<F extends string, V extends number, P extends TProperties>(
  format: F,
  version: V,
  properties: P,
  options: {description: string},
) {
  return Closed({format: Type.Literal(format), version: Type.Literal(version), ...properties}, options)
}

// Errors ---------------------------------------------------------------------------------------------------------

/** One problem the engine or runner found: where (`path`, a JSON pointer or file), and what. */
export const CliDiagnosticSchema = define(
  'cli/error',
  'diagnostic',
  Closed(
    {
      severity: Type.Enum(['error', 'warning']),
      code: Type.String(),
      path: Type.String({
        description:
          'A JSON pointer into the extraction; for `INVALID_DEFINITION`, the definition file, relative to the repository; or empty.',
      }),
      message: Type.String(),
      entityId: Type.Optional(Type.String({description: 'The entity the problem is about, when there is one.'})),
      location: Type.Optional(
        Closed(
          {path: Type.String(), line: Count, column: Count},
          {description: 'For `INVALID_DEFINITION`, the line and column of the problem in the definition file.'},
        ),
      ),
      pointer: Type.Optional(
        Type.String({description: 'For `INVALID_DEFINITION`, a JSON pointer to the invalid value, when the error names one.'}),
      ),
    },
    {description: 'One problem the engine or runner found.'},
  ),
)

/** The JSON Schema of a failure report, `cli/error#/$defs/report`: a `projections.error` document's `error`, and a failed `check` step's. */
export const CliErrorReportSchema = define(
  'cli/error',
  'report',
  Closed(
    {
      code: Type.Enum([
        'TRUST_REQUIRED',
        'INSTALL_NEEDS_NETWORK',
        'EXTRACTOR_FAILED',
        'INVALID_EXTRACTION',
        'INVALID_INPUT',
        'INVALID_DEFINITION',
        'NOT_COMPARABLE',
        'PROJECTION_EXISTS',
        'LANGUAGE_REQUIRED',
        'ERROR',
      ]),
      message: Type.String(),
      part: Type.Optional(
        Type.Enum(['definition', 'projection', 'schema', 'pairing'], {
          description:
            "For `NOT_COMPARABLE`, what of the two extractions differs: `definition`, the projection's definition or its extractor's or comparator's sources; `projection`, the projection itself; `schema`, their domain schemas; or `pairing`, when the Engine couldn't pair them at all.",
        }),
      ),
      hint: Type.Optional(Type.String({description: 'What to do next.'})),
      diagnostics: Type.Array(CliDiagnosticSchema),
      stderr: Type.Optional(Type.String({description: "A failed extractor's standard error, for `EXTRACTOR_FAILED`."})),
      failure: Type.Optional(
        Closed(
          {
            summary: Type.String({description: "What went wrong, in the extractor's words."}),
            first: Type.Optional(
              Closed(
                {
                  message: Type.String(),
                  path: Type.Optional(Type.String()),
                  line: Type.Optional(Count),
                  column: Type.Optional(Count),
                  code: Type.Optional(Type.String({description: "The tool's own code for the error, such as `TS2304`."})),
                },
                {description: 'The first error it found, located when it knows where.'},
              ),
            ),
          },
          {
            description:
              "For `EXTRACTOR_FAILED`, the failure the extractor reported itself (the protocol's failure report), as fields: a script reads these rather than `message`, which words them for a person. Absent when it reported none.",
          },
        ),
      ),
      words: Type.Optional(
        Type.Unsafe<StructuredMessage[]>({
          ...wordsSchema,
          description:
            "For `EXTRACTOR_FAILED`, the failure summary the extractor reported, as messages of the extractor SDKs' catalog (`packages/extractors/sdk/messages/en.json`), shown in order, when its SDK said it in its own words: a viewer words them in its language in place of the summary within `message`. Absent for a summary in the extractor's own words.",
        }),
      ),
    },
    {description: 'What failed (a stable code), where, the evidence and what to do next.'},
  ),
)

/** The JSON Schema of `projections.error`, what a command run with `--json` or `--output` prints when it fails. */
export const CliErrorSchema = define(
  'cli/error',
  undefined,
  Document(
    'projections.error',
    {error: CliErrorReportSchema},
    {description: 'What a command run with `--json` or `--output` prints to stdout when it fails, besides its message on stderr.'},
  ),
)

// Definitions ----------------------------------------------------------------------------------------------------

/** An invalid definition file's diagnostic: its code, the file and the line and column of the problem. */
export const DefinitionDiagnosticSchema = define(
  'cli/list',
  'definitionDiagnostic',
  Closed({
    code: Type.String(),
    severity: Type.Enum(['error', 'warning']),
    message: Type.String(),
    path: Type.String({description: 'The definition file, relative to the repository.'}),
    location: Closed({path: Type.String(), line: Count, column: Count}),
    pointer: Type.Optional(Type.String({description: 'A JSON pointer to the invalid value, when the error names one.'})),
  }),
)

/** A definition file that doesn't load: its ID when it has a readable one, its path and why. */
export const InvalidDefinitionSchema = define(
  'cli/list',
  'invalidDefinition',
  Closed({
    id: Nullable(Type.String(), {description: "The file's `id`, when it has a readable one."}),
    path: Type.String(),
    diagnostics: Type.Array(DefinitionDiagnosticSchema),
  }),
)
