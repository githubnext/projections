// What a frame sends about its environment, and the selection and hover a view that isn't selectable never passes.
import type {HostMessage, InitPayload, RendererEnvironment, RendererMessage} from '@githubnext/projections-renderer-sdk/protocol'

/** The environment an init carries, to send again on its own. */
export function environmentOf(init: InitPayload): RendererEnvironment {
  const {theme, reducedMotion, locale, pane, selectable} = init
  return {theme, reducedMotion, locale, ...(pane ? {pane} : {}), ...(selectable === undefined ? {} : {selectable})}
}

const selecting = new Set<string>(['select', 'hover'])

/** Whether a message selects or hovers in a view where nothing can be selected: the frame passes it neither way. */
export function unselectable(init: InitPayload, message: HostMessage | RendererMessage): boolean {
  return init.selectable === false && selecting.has(message.type)
}

/**
 * A message as the frame sends it, or undefined when it isn't sent (`unselectable`). An init or environment says how
 * the frame is sized (it follows the renderer's height unless it fills its container) and whether the view is
 * selectable as the frame has it, so a new init after `setEnvironment` keeps what the frame enforces.
 */
export function outgoing(message: HostMessage, init: InitPayload, fill: boolean): HostMessage | undefined {
  if (unselectable(init, message)) return undefined
  if (message.type !== 'init' && message.type !== 'environment') return message
  const {selectable: _selectable, ...rest} = message
  return {...rest, sizing: fill ? 'fill' : 'content', ...(init.selectable === undefined ? {} : {selectable: init.selectable})}
}
