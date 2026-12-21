// A kit renderer that draws a `GraphCanvas` with the Changes scope, for graph-relayout.spec.ts, whose page hosts it in a
// frame. The spec widens a card's detail (`pk-test-suffix` events) to lay the scope out again while a switch moves it,
// and can hold that layout back until the move has landed (`pk-test-hold`, see graph-relayout-hold.ts).
import {createElement, useEffect, useState} from 'react'
import {rendererFragment} from '@githubnext/projections-renderer-sdk/protocol'
import {GraphCanvas, graphCanvasControls, mountRenderer, type RendererProps} from '../src/react.js'
import '../react.css'
import {holdLayoutsOnRequest} from './graph-relayout-hold.js'

holdLayoutsOnRequest()
location.hash = rendererFragment('graph-relayout-page-channel-0001', 'null', 'light')

function View(props: RendererProps) {
  // What the cards' detail says after the version, which the spec changes.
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
    badges: () => undefined,
    subtitle: () => undefined,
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

mountRenderer(View, {
  name: 'graph-relayout-page',
  capabilities: {changeHighlighting: 'supported'},
  controls: graphCanvasControls,
  scope: {layout: 'subset', groups: true},
})
