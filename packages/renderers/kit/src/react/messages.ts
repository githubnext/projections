// The kit's words inside a renderer: the shell provides them, the renderer's replacements (`MountOptions.messages`)
// applied, and every component reads them here.
import {createContext, use} from 'react'
import {kitMessages, type KitMessageId, type KitMessages} from '../messages.js'
import {statusLabels, statusMessageIds, type StatusPart} from '../emphasis.js'

/** The kit's words for the components inside a renderer; the English defaults outside one. */
export const KitMessagesContext = createContext<KitMessages>(kitMessages)

/**
 * One of the kit's fixed words (`kitMessages`), as the renderer says it: its replacement from `MountOptions.messages`,
 * else its English default.
 */
export function useKitMessage(id: KitMessageId): string {
  return use(KitMessagesContext)[id]
}

/** Every one of the kit's words, for the kit's framework-free helpers that word a change (`statusParts`, `describeChange`). */
export function useKitMessages(): KitMessages {
  return use(KitMessagesContext)
}

/**
 * `parts` worded in `messages`: each part the kit worded (its English word for its status, `statusLabels`, as
 * `statusParts` gives it) takes the renderer's word for that status; a domain's own wording (`Replace`) and an
 * explanation (`StatusPart.explainsChange`) stay as they are.
 */
export function inKitWords(parts: readonly StatusPart[], messages: KitMessages): readonly StatusPart[] {
  if (messages === kitMessages) return parts
  return parts.map(part =>
    !part.explainsChange && part.label === statusLabels[part.status] ? {...part, label: messages[statusMessageIds[part.status]]} : part,
  )
}

/** The changes whose word a status shows. */
const wordedStatuses = ['added', 'removed', 'modified', 'renamed'] as const

/** The most characters a status word takes in `messages`. */
function longestStatusWord(messages: KitMessages): number {
  return Math.max(...wordedStatuses.map(status => messages[statusMessageIds[status]].length))
}

/**
 * How many characters longer the renderer's longest status word is than the kit's English one (0 when it isn't), which
 * the status cells' reserved width (`--pk-status-width`) grows by, so a status column fits its words before any shows.
 */
export function statusWordsExtra(messages: KitMessages): number {
  return Math.max(0, longestStatusWord(messages) - longestStatusWord(kitMessages))
}
