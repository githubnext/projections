import {sdkVersionMeta} from '@githubnext/projections-renderer-sdk/protocol'
import type {RendererSdk} from '../types.js'

/** How the SDK's client posts the `drawn` message, as a bundle's script holds it, minified or not. */
const drawnSender = /type\s*:\s*["']drawn["']/u

/**
 * The check probe's own script, as it runs when the probe loads: a host inlines it in the renderer document, and its
 * own messages (`host-selected`'s `drawn`) aren't the renderer's.
 */
const probeScript: Element | null = typeof document === 'undefined' ? null : document.currentScript

/**
 * The renderer SDK this document carries (`RendererSdk`): the version its bundle records, and whether a script of the
 * renderer's own, inline as a bundle holds it, sends `drawn`. `probe` is left out of the scripts read.
 */
export function rendererSdk(root: Pick<Document, 'querySelector' | 'querySelectorAll'> = document, probe = probeScript): RendererSdk {
  const recorded = root.querySelector<HTMLMetaElement>(`meta[name="${sdkVersionMeta}"]`)?.content.trim() ?? ''
  const scripts = [...root.querySelectorAll('script:not([src])')].filter(script => script !== probe).map(script => script.textContent)
  return {version: recorded === '' ? null : recorded, sendsDrawn: scripts.some(text => drawnSender.test(text))}
}
