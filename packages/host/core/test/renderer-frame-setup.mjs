// A `RendererFrame` in a fake window, for tests that speak the frame protocol without a browser.
import {RendererFrame} from '../dist/frame.js'

const noop = () => undefined

/** A window, its frame's contentWindow, the messages the frame sent its renderer, and a way to answer as the renderer. */
export function setup(options = {}) {
  const listeners = new Set()
  const sent = []
  const contentWindow = {postMessage: data => sent.push(data)}
  const view = {
    location: {href: 'http://host.test/', origin: 'http://host.test'},
    crypto: globalThis.crypto,
    performance: globalThis.performance,
    btoa: globalThis.btoa,
    setTimeout: () => 0,
    clearTimeout: noop,
    requestAnimationFrame: () => 0,
    cancelAnimationFrame: noop,
    addEventListener: (type, listener) => type === 'message' && listeners.add(listener),
    removeEventListener: (type, listener) => listeners.delete(listener),
    getComputedStyle: () => ({}),
  }
  const iframe = {
    contentWindow,
    style: {},
    dataset: {},
    attributes: {},
    clientWidth: 800,
    clientHeight: 600,
    isConnected: true,
    setAttribute(name, value) {
      this.attributes[name] = value
    },
    getAttribute(name) {
      return this.attributes[name] ?? null
    },
    removeAttribute: noop,
    addEventListener: noop,
    removeEventListener: noop,
    getBoundingClientRect: () => ({width: 800, height: 600, left: 0, top: 0}),
    remove: noop,
  }
  const container = {ownerDocument: {createElement: () => iframe, defaultView: view}, append: noop}
  const events = []
  const document = {protocolVersion: 0, schema: 'graph/v0', entities: [], relationships: []}
  const init = generation => ({
    projection: {id: 'p', title: 'P', renderer: 'graph'},
    mode: 'extraction',
    extraction: {...document, generation},
    theme: {colorMode: 'light', tokens: {}},
    reducedMotion: false,
    locale: 'en',
  })
  const frame = new RendererFrame({
    container,
    url: '/graph/index.html',
    title: 'Graph',
    init: init(1),
    onEvent: event => events.push(event),
    window: view,
    ...options,
  })
  const channel = new URLSearchParams(new URL(iframe.src ?? frame.iframe.src ?? iframe.attributes.src).hash.slice(1)).get('channel')
  const answer = message => {
    for (const listener of Array.from(listeners)) {
      listener({data: {projections: 0, channel, ...message}, source: contentWindow, origin: 'null'})
    }
  }
  return {frame, events, sent, answer, init, channel, src: iframe.src}
}
