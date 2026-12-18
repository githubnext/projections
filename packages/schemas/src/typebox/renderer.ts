import Type from 'typebox'
import {
  comparisonModes,
  domainSchemas,
  maxDisplayNameLength,
  maxKindNounLength,
  maxRendererAccepts,
  maxRendererNouns,
  maxJsxNameLength,
  maxPackageNameLength,
  maxRendererHandles,
  maxRendererNests,
  maxRendererPaceStepMs,
  minRendererPaceStepMs,
  maxRendererSourcePathLength,
  maxRendererStyles,
  rendererCapabilityFlags,
  rendererRuntimes,
  vocabularyNames,
} from '../constants.js'
import {annotated, Closed, Dictionary, NonBlank} from './support.js'

const NounText = Type.String({minLength: 1, maxLength: maxKindNounLength, pattern: '\\S'})

/** The manifest's fields, which a renderer's source holds too. */
const manifestProperties = {
  format: Type.Literal('projections.renderer'),
  version: Type.Literal(0),
  name: Type.String({pattern: '^[a-z0-9][a-z0-9-]{0,63}$', description: 'The bundle directory name, such as `basic`.'}),
  title: NonBlank({maxLength: maxDisplayNameLength, description: "The renderer's name in hosts' messages and menus."}),
  handles: Type.Array(Type.String({pattern: '^[a-z0-9][a-z0-9/.-]{0,63}$'}), {
    maxItems: maxRendererHandles,
    description: 'The definition renderer names the bundle presents, such as `["graph", "dag"]`.',
  }),
  nests: Type.Optional(
    Type.Array(Type.String({pattern: '^[a-z0-9][a-z0-9-]{0,63}$'}), {
      minItems: 1,
      maxItems: maxRendererNests,
      uniqueItems: true,
      description:
        'The built-in renderers the bundle runs in frames of its own (`document-request`), by name or a name one handles. A host supplies a custom renderer only these; a page that carries a custom renderer carries only these besides the one for its schema.',
    }),
  ),
  comparisonModes: Type.Optional(
    Type.Array(Type.Enum([...comparisonModes]), {
      minItems: 1,
      uniqueItems: true,
      description: 'The comparison modes the bundle supports; absent means side by side, animated and swipe.',
    }),
  ),
  accepts: Type.Optional(
    Type.Array(Closed({schema: Type.Enum([...domainSchemas]), vocabulary: Type.Optional(Type.Enum([...vocabularyNames]))}), {
      minItems: 1,
      maxItems: maxRendererAccepts,
      uniqueItems: true,
      description: 'The extractions the bundle presents, by domain schema and optional vocabulary; absent means any.',
    }),
  ),
  nouns: Type.Optional(
    Dictionary(
      Type.Union([
        Type.Literal(false),
        Closed({
          singular: NounText,
          plural: NounText,
          summary: Type.Optional(Type.Literal(false, {description: 'The summary bar leaves the kind out, though the renderer names it.'})),
        }),
      ]),
      {
        description:
          "The renderer's words for the kinds it draws, keyed by kind or by collection and kind (`entities:index`): a singular and plural noun, or `false` for a kind it never draws.",
        maxProperties: maxRendererNouns,
        propertyNames: {pattern: '^(?:(?:entities|relationships):)?[\\s\\S]{1,256}$'},
      },
    ),
  ),
}

/**
 * The JSON Schema of `renderer.json`, the manifest a renderer bundle ships beside its `index.html`, as the renderer
 * SDK's `parseRendererManifest` reads it.
 */
export const RendererManifestSchema = Closed(manifestProperties, {
  description:
    '`renderer.json`, the manifest a renderer bundle ships beside its `index.html`: its name, the definition renderers it presents, and optionally the comparison modes and extractions it supports and its words for the kinds it draws.',
})

/** A module or stylesheet in the renderer's package, relative to it, with `/` separators. */
const SourcePath = Type.String({
  minLength: 1,
  maxLength: maxRendererSourcePathLength,
  pattern: '^(?!/)(?![A-Za-z]:)(?!.*(?:^|/)\\.\\.(?:/|$))[^\\\\]+$',
})

/**
 * The JSON Schema of a renderer package's own `renderer.json`, its source: the manifest's fields, plus how to build it,
 * as data. The build writes the manifest (`RendererManifestSchema`) without the build fields.
 */
export const RendererSourceSchema = Closed(
  {
    ...manifestProperties,
    runtime: Type.Enum([...rendererRuntimes], {
      description:
        "The shared runtime the host supplies: `react` (React and the kit's React half, on top of `sdk`), `sdk` (the framework-free renderer SDK and kit) or `none` (nothing; the build bundles everything it imports).",
    }),
    view: Type.Optional(
      annotatedPath(
        'A module exporting the renderer\'s React component as `View` (or its default export), which the build mounts with the kit; only with `runtime: "react"`. Give exactly one of `view` and `entry`.',
      ),
    ),
    entry: Type.Optional(
      annotatedPath(
        'The module that starts the renderer: it connects to the host itself, in any framework or none. Give exactly one of `view` and `entry`.',
      ),
    ),
    jsx: Type.Optional(
      Type.Union(
        [
          Closed({
            importSource: Type.String({
              minLength: 1,
              maxLength: maxPackageNameLength,
              description: 'The package whose automatic JSX runtime compiles JSX, such as `react` or `preact`.',
            }),
          }),
          Closed({
            factory: Type.String({minLength: 1, maxLength: maxJsxNameLength, description: 'The function JSX elements call, such as `h`.'}),
            fragment: Type.Optional(
              Type.String({minLength: 1, maxLength: maxJsxNameLength, description: 'The fragment JSX `<>` uses, such as `Fragment`.'}),
            ),
          }),
        ],
        {description: 'How to compile JSX; absent, the build reads `jsx` and `jsxImportSource` from `tsconfig.json`.'},
      ),
    ),
    styles: Type.Optional(
      Type.Array(SourcePath, {
        minItems: 1,
        maxItems: maxRendererStyles,
        uniqueItems: true,
        description: 'Plain CSS stylesheets to include besides those its modules import.',
      }),
    ),
    capabilities: Type.Optional(
      Closed(
        {
          changeHighlighting: Type.Optional(
            Type.Enum(['supported', 'none'], {description: 'Whether the view emphasizes changes; absent means `supported`.'}),
          ),
          pace: Type.Optional(Closed({stepMs: Type.Integer({minimum: minRendererPaceStepMs, maximum: maxRendererPaceStepMs})})),
          ...Object.fromEntries(rendererCapabilityFlags.map(flag => [flag, Type.Optional(Type.Boolean())])),
        },
        {description: 'The capabilities the generated entry declares for a `view`; an `entry` declares its own when it connects.'},
      ),
    ),
  },
  {
    description:
      "A renderer package's own `renderer.json`: the manifest its build writes, plus how to build it (its runtime, its view or entry, JSX and stylesheets), as data, so a build runs none of the package's code.",
    // The rules between fields, as `parseRendererSource` checks them: exactly one of `view` and `entry`; a `view` only
    // with `runtime: "react"`; `capabilities` only for a `view`.
    oneOf: [{required: ['view']}, {required: ['entry']}],
    allOf: [
      {if: {required: ['view']}, then: {properties: {runtime: {const: 'react'}}}},
      {if: {required: ['capabilities']}, then: {required: ['view']}},
    ],
  },
)

function annotatedPath(description: string) {
  return annotated(SourcePath, {description})
}
