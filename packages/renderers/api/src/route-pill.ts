// What a route's method pill shows in the API renderer's diff, and the field change its pills already say.
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {routeMethod} from './routes.js'
import {routeMethodFields} from './constants.js'

/** What a route's method pill shows (`routePill`). */
export interface RoutePill {
  change?: 'added' | 'removed'
  was?: string
  now?: string
}

/** A pill showing nothing of a change: its own row isn't a route in the diff. */
export const plainPill: RoutePill = {}

/**
 * What a route's method pill shows in the diff (`DeclarationName`, `shown` where its row is a route in the diff): the
 * route's own change, where it was added or removed, which the pill takes; and the method it had, where its method alone changed and its path didn't (`PUT /x`
 * to `PATCH /x`), which the kit's change pills show in place of its previous label.
 */
export function routePill(row: EntityChange<Entity>, shown: boolean): RoutePill {
  const {status, before: previous} = row
  if (!shown) return {}
  if (status === 'added' || status === 'removed') return {change: status}
  const entity = row.after
  const now = entity ? routeMethod(entity.label) : undefined
  const was = previous ? routeMethod(previous.label) : undefined
  if (!entity || previous === undefined || now === undefined || was === undefined || now === was) return {}
  return previous.label.slice(was.length) === entity.label.slice(now.length) ? {was, now} : {}
}

/** A field's value as a route's methods read (`['POST', 'PUT']` as `POST|PUT`), or nothing for any other value. */
function methodsOf(value: unknown): string | undefined {
  if (typeof value === 'string') return value
  if (Array.isArray(value) && value.every(item => typeof item === 'string')) return value.join('|')
  return undefined
}

/**
 * Whether a changed `data` field is the method change a route's pills already show (`routePill`'s `was` and `now`),
 * such as Rails' `verbs: PUT → PATCH`: its row leaves it out of its other changes rather than saying it twice. Only a
 * field that holds the route's methods (`routeMethodFields`) is; any other field stays, whatever its values.
 */
export function showsMethodChange(change: {path: string; before?: unknown; after?: unknown}, was: string, now: string): boolean {
  return routeMethodFields.has(change.path) && methodsOf(change.before) === was && methodsOf(change.after) === now
}

/** Whether a row names its previous label: it was relabeled, and its pills don't already show how (`RoutePill.was`). */
export function showsPreviousLabel(previous: Entity | undefined, entity: Entity, pill: RoutePill): previous is Entity {
  return previous !== undefined && previous.label !== entity.label && pill.was === undefined
}
