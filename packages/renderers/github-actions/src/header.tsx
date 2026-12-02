// A card's subtitle: what sums it up, each part after a middot, for the kit card's `subtitle` slot.
import type {ReactNode} from 'react'

/** What sums the card up, under its title, each part after a middot: `6 runs · fail-fast off · times out after 40 min`. */
export function subtitle(parts: readonly {key: string; node: ReactNode}[]): ReactNode {
  if (!parts.length) return undefined
  return parts.map((part, index) => (
    <span key={part.key}>
      {index > 0 && ' · '}
      {part.node}
    </span>
  ))
}
