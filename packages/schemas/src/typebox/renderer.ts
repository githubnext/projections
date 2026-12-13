import Type from 'typebox'
import {
  comparisonModes,
  domainSchemas,
  maxDisplayNameLength,
  maxKindNounLength,
  maxRendererAccepts,
  maxRendererNouns,
  maxRendererHandles,
  vocabularyNames,
} from '../constants.js'
import {Closed, Dictionary, NonBlank} from './support.js'

const NounText = Type.String({minLength: 1, maxLength: maxKindNounLength, pattern: '\\S'})

/**
 * The JSON Schema of `renderer.json`, the manifest a renderer bundle ships beside its `index.html`, as the renderer
 * SDK's `parseRendererManifest` reads it.
 */
export const RendererManifestSchema = Closed(
  {
    format: Type.Literal('projections.renderer'),
    version: Type.Literal(0),
    name: Type.String({pattern: '^[a-z0-9][a-z0-9-]{0,63}$', description: 'The bundle directory name, such as `basic`.'}),
    title: NonBlank({maxLength: maxDisplayNameLength, description: "The renderer's name in hosts' messages and menus."}),
    handles: Type.Array(Type.String({pattern: '^[a-z0-9][a-z0-9/.-]{0,63}$'}), {
      maxItems: maxRendererHandles,
      description: 'The definition renderer names the bundle presents, such as `["graph", "dag"]`.',
    }),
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
            summary: Type.Optional(
              Type.Literal(false, {description: 'The summary bar leaves the kind out, though the renderer names it.'}),
            ),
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
  },
  {
    description:
      '`renderer.json`, the manifest a renderer bundle ships beside its `index.html`: its name, the definition renderers it presents, and optionally the comparison modes and extractions it supports and its words for the kinds it draws.',
  },
)
