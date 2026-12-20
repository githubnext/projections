// Folds of mass changes (the kit's `useMassFolds`): what a fold's card, row or tag carries for the host.
import {createContext, use} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import {isMassFold} from '@githubnext/projections-renderer-kit'
import {useMedium} from '@githubnext/projections-renderer-kit/react'
import {entityAliasesAttribute} from '@githubnext/projections-renderer-sdk/interactions'

/** The items a closed fold presents (`MassFolding.aliases`). */
export const FoldAliases = createContext<(id: string) => readonly string[] | undefined>(() => undefined)

/** Whether a fold is open: its items drawn on their own, and it the way to fold them again. */
export const isOpenFold = (entity: Entity) => entity.data?.open === true

/**
 * A fold's attributes: whether it is open, that activating it is an action rather than a selection, and while closed
 * the items it presents (`data-entity-aliases`), so the host's selection, hover and filter of one find it. None for
 * anything else.
 */
export function useFoldAttributes(entity: Entity | undefined): Record<string, string> {
  const aliases = use(FoldAliases)
  // In a still image a fold opens nothing: it presents what it folds, but isn't an action.
  const still = useMedium() === 'static'
  if (!entity || !isMassFold(entity.id)) return {}
  const presents = aliases(entity.id)
  return {
    'data-fold': isOpenFold(entity) ? 'open' : 'closed',
    ...(still ? {} : {'data-projections-action': ''}),
    ...(presents !== undefined && presents.length > 0 ? {[entityAliasesAttribute]: JSON.stringify(presents)} : {}),
  }
}

/** A fold's chevrons: pointing apart while it is closed, together once it is open. */
export function FoldIcon({open}: {open: boolean}) {
  return (
    <svg className="database-fold-icon" viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      <path
        d={open ? 'M5 3l3 3 3-3M5 13l3-3 3 3' : 'M5 6l3-3 3 3M5 10l3 3 3-3'}
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  )
}
