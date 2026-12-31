// Texts as entries (decisions 0093 and 0119): a saved extraction's limitations and a comparison's notices, each its
// English and the CLI's words for it.
import Type, {type TSchema} from 'typebox'
import {maxMessageLength} from '../constants.js'
import {annotated, Closed, define} from './support.js'
import {type StructuredMessage, wordsSchema} from './words.js'

/** What an entry's descriptions say: its English, its words, and the entry itself. */
interface EntryWords {
  message: string
  words: string
  entry: string
}

/** One entry of `document`'s `$defs/<name>`: a text's English as `message` (`english`), and the CLI's words for it. */
function entry<E extends TSchema>(document: string, name: string, english: E, descriptions: EntryWords) {
  return define(
    document,
    name,
    Closed(
      {
        message: annotated(english, {description: descriptions.message}),
        words: Type.Optional(Type.Unsafe<StructuredMessage[]>({...wordsSchema, description: descriptions.words})),
      },
      {description: descriptions.entry},
    ),
  )
}

/**
 * The JSON Schema of one `LimitationEntry`, the saved extraction schema's `$defs/limitationEntry`: a limitation's English
 * and, where the CLI said it in its catalog's words, those words.
 */
export const LimitationEntrySchema = entry('extraction-document', 'limitationEntry', Type.String({minLength: 1}), {
  message: 'The limitation in English, as `limitations` says it.',
  words:
    "The limitation as messages of the CLI's catalog (`packages/cli/messages/en.json`), shown in order: a viewer words them in its language in place of `message`. Absent for a limitation the CLI didn't word.",
  entry: 'One limitation of the extraction: what the run left out or relied on.',
})

/**
 * The JSON Schema of one `NoticeEntry`, the saved comparison schema's `$defs/noticeEntry`: a notice's English, of at
 * most 4,096 characters, and, where the CLI said it in its catalog's words, those words.
 */
export const NoticeEntrySchema = entry('comparison-document', 'noticeEntry', Type.String({minLength: 1, maxLength: maxMessageLength}), {
  message: 'The notice in English, as `notices` says it.',
  words:
    "The notice as messages of the CLI's catalog (`packages/cli/messages/en.json`), shown in order: a viewer words them in its language in place of `message`. Absent for a notice the CLI didn't word, such as one worded from the comparison's `attribution` or its sides' `missingInputs`, which hosts word from that data.",
  entry: 'One notice: what qualifies the comparison, such as how its revisions define the projection differently.',
})
