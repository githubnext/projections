// Data attributes the SDK sets on elements: the environment's on the theme target, and the view's on the document root.
import type {HostMessage} from '../protocol.js'

/** Sets `data-<name>` to `value`, or removes it when `value` is undefined. */
export function setData(element: HTMLElement, name: string, value: string | undefined): void {
  if (value === undefined) element.removeAttribute(`data-${name}`)
  else element.setAttribute(`data-${name}`, value)
}

/**
 * Marks the document root `data-selectable="false"` while the host's view is read-only (`RendererEnvironment
 * .selectable`), from each `init` and `environment`, whether or not the renderer applies the host's theme: the ring
 * stylesheet, and renderers' own hover styles, draw no hover or selection affordance there.
 */
export function markSelectable(view: Window, message: HostMessage): void {
  // A window without a document (a test's) has nothing to mark.
  const root = (view.document as Document | undefined)?.documentElement
  if (!root || (message.type !== 'init' && message.type !== 'environment')) return
  setData(root, 'selectable', message.selectable === false ? 'false' : undefined)
}
