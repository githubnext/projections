import {sdkVersionMeta} from '@githubnext/projections-renderer-sdk/protocol'
import type {RendererSdk} from '../types.js'

/** How the SDK's client posts the `drawn` message, as a bundle's script holds it, minified or not. */
const drawnSender = /type\s*:\s*["']drawn["']/u

/** The renderer SDK this document carries (`RendererSdk`). */
export function rendererSdk(root: Document = document): RendererSdk {
  const recorded = root.querySelector<HTMLMetaElement>(`meta[name="${sdkVersionMeta}"]`)?.content.trim() ?? ''
  const scripts = [...root.querySelectorAll('script:not([src])')].map(script => script.textContent)
  return {version: recorded === '' ? null : recorded, sendsDrawn: scripts.some(text => drawnSender.test(text))}
}
