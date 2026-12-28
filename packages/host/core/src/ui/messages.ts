// The host's words inside its UI: every component reads them here (`hostMessages`).
import {createContext, use} from 'react'
import {hostMessages, type HostMessageId, type HostMessages} from '../messages.js'

/** The host's words for its components: the English, until a host gives others. */
export const HostMessagesContext = createContext<HostMessages>(hostMessages)

/** One of the host's fixed words (`hostMessages`). */
export function useHostMessage(id: HostMessageId): string {
  return use(HostMessagesContext)[id]
}

/** Every one of the host's words, for a component that says several, or formats one (`formatHostMessage`). */
export function useHostMessages(): HostMessages {
  return use(HostMessagesContext)
}
