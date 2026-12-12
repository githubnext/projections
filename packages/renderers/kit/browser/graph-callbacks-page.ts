// A kit renderer that draws a `GraphCanvas` with inline callbacks, a new function for each on every render, as a
// renderer written without memoizing them does, for graph-callbacks.spec.ts, whose page hosts it in a frame. It counts
// its renders (`graphRenders`), so the spec sees whether the canvas settles.
import {createElement} from 'react'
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
  return createElement(GraphCanvas, {
    ...props,
    detail: entity => (typeof entity.data?.version === 'string' ? entity.data.version : undefined),
    prose: () => false,
    kindLine: entity => ({text: entity.kind}),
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
