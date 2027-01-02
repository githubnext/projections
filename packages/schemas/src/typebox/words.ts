// Producers' structured messages (decision 0222): what a producer said, as its catalog's message IDs and their
// arguments, which hosts word in the viewer's language beside the English the producer wrote.
import {
  maxMessageArgumentItems,
  maxMessageArgumentNameLength,
  maxMessageArguments,
  maxMessageIdLength,
  maxWordsMessages,
  messageIdPattern,
} from '../constants.js'

/** A message argument's value: data shown as written, a scalar or a list of them. */
export type MessageArgument = string | number | boolean | null | (string | number | boolean | null)[]

/** One message of a producer's catalog: its ID and its arguments. */
export interface StructuredMessage {
  id: string
  args: Record<string, MessageArgument>
}

const scalar = {anyOf: [{type: 'string'}, {type: 'number'}, {type: 'boolean'}, {type: 'null'}]}

/** The JSON Schema of `words`: a producer's messages, shown in order. */
export const wordsSchema = {
  description:
    "What a producer said, as messages of its catalog (`messages/en.json` beside its code), shown in order: hosts word each in the viewer's language, and fall back to the English beside it. Absent where a team wrote the words itself.",
  type: 'array',
  minItems: 1,
  maxItems: maxWordsMessages,
  items: {
    type: 'object',
    additionalProperties: false,
    required: ['id', 'args'],
    properties: {
      id: {
        type: 'string',
        maxLength: maxMessageIdLength,
        pattern: messageIdPattern,
        description: 'The message ID: its producer, a dot and a kebab-case name (`rules.value-outside`).',
      },
      args: {
        type: 'object',
        description: "The message's arguments by name: data shown as written, each a scalar or a list of them.",
        maxProperties: maxMessageArguments,
        propertyNames: {minLength: 1, maxLength: maxMessageArgumentNameLength},
        additionalProperties: {anyOf: [scalar, {type: 'array', maxItems: maxMessageArgumentItems, items: scalar}]},
      },
    },
  },
} as const
