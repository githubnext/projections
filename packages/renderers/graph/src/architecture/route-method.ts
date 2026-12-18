// The request method a route leads with (`GET` of `GET /api/orders/{id}`), which its card and the **Runs in** rows of
// the cards it runs draw as the kit's pill (`SvgHttpMethod`).
import type {Entity} from '@githubnext/projections-schemas'
import {parseHttpRoute} from '@githubnext/projections-renderer-kit'

/** A route's request method, from its label (`parseHttpRoute`), or none for any other entity. */
export function routeMethod(entity: Pick<Entity, 'kind' | 'label'>): string | undefined {
  return entity.kind === 'route' ? parseHttpRoute(entity.label)?.method : undefined
}
