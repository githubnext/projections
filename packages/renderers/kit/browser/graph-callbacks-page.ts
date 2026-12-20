// A kit renderer that draws a `GraphCanvas` with inline callbacks, a new function for each on every render, as a
// renderer written without memoizing them does, for graph-callbacks.spec.ts, whose page hosts it in a frame. It counts
// its renders (`graphRenders`), so the spec sees whether the canvas settles.
import {createElement, useEffect, useState} from 'react'
import {rendererFragment} from '@githubnext/projections-renderer-sdk/protocol'
import {GraphCanvas, graphCanvasControls, mountRenderer, type RendererProps} from '../src/react.js'
import '../react.css'

location.hash = rendererFragment('graph-callbacks-page-channel-0001', 'null', 'light')

declare global {
  var graphRenders: number
}
globalThis.graphRenders = 0

function View(props: RendererProps) {
  globalThis.graphRenders++
  // What the card's detail says after the version, which the spec changes (`pk-test-suffix` events).
  const [suffix, setSuffix] = useState('')
  useEffect(() => {
    const listener = (event: Event) => {
      if (event instanceof CustomEvent && typeof event.detail === 'string') setSuffix(event.detail)
    }
    addEventListener('pk-test-suffix', listener)
    return () => removeEventListener('pk-test-suffix', listener)
  }, [])
  return createElement(GraphCanvas, {
    ...props,
    detail: entity => (typeof entity.data?.version === 'string' ? `${entity.data.version}${suffix}` : undefined),
    prose: () => false,
    method: () => undefined,
    kindLine: entity => ({text: entity.kind}),
    kindLabel: kind => (kind === 'package' ? 'Package' : undefined),
    describeStatus: () => undefined,
    badges: entity => (entity.kind === 'package' ? [{text: 'npm'}] : undefined),
    subtitle: entity => `The ${entity.label} package`,
    icon: () => 'package',
    accent: () => undefined,
    relationshipColor: () => undefined,
    holdsChanges: () => false,
    aliases: () => undefined,
    synthetic: () => false,
    syntheticAction: () => undefined,
    compact: () => false,
    changedFields: () => undefined,
    changedRelationshipFields: () => undefined,
  })
}

mountRenderer(View, {name: 'graph-callbacks-page', capabilities: {changeHighlighting: 'supported'}, controls: graphCanvasControls})
