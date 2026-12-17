// What a nested renderer's `init` becomes when its host sends a newer environment (`embedRenderer`).
import type {InitPayload, RendererEnvironment} from '../protocol.js'

/**
 * `init` with a newer environment, or as it is without one. What the environment omits of the view's flags (`medium`,
 * `selectable`) returns to its default, a live and selectable view, rather than keeping the earlier `init`'s, and
 * `sizing` stays unless it says.
 */
export function withEnvironment(init: InitPayload, environment: RendererEnvironment | undefined): InitPayload {
  if (!environment) return init
  const {medium: _medium, selectable: _selectable, ...rest} = init
  return {...rest, ...environment, sizing: environment.sizing ?? init.sizing ?? 'fill'}
}
