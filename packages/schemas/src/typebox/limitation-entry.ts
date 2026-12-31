// A saved extraction's limitation as an entry (decisions 0093 and 0119): its English, and the CLI's words for it.
import Type from 'typebox'
import {annotated, Closed, define} from './support.js'
import {type StructuredMessage, wordsSchema} from './words.js'

const NonEmpty = Type.String({minLength: 1})

/**
 * The JSON Schema of one `LimitationEntry`, the saved extraction schema's `$defs/limitationEntry`: a limitation's English
 * and, where the CLI said it in its catalog's words, those words.
 */
export const LimitationEntrySchema = define(
  'extraction-document',
  'limitationEntry',
  Closed(
    {
      message: annotated(NonEmpty, {description: 'The limitation in English, as `limitations` says it.'}),
      words: Type.Optional(
        Type.Unsafe<StructuredMessage[]>({
          ...wordsSchema,
          description:
            "The limitation as messages of the CLI's catalog (`packages/cli/messages/en.json`), shown in order: a viewer words them in its language in place of `message`. Absent for a limitation the CLI didn't word.",
        }),
      ),
    },
    {description: 'One limitation of the extraction: what the run left out or relied on.'},
  ),
)
