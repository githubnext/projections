import '@githubnext/projections-renderer-kit/react.css'
import './styles.css'
import {zoomControls} from '@githubnext/projections-renderer-kit'
import {mountRenderer} from '@githubnext/projections-renderer-kit/react'
import {DependencyInjectionRenderer} from './renderer.js'
import {dependencyInjectionFacts} from './summary.js'
import {accepts} from './accepts.js'
import {declaredNouns} from './declared-nouns.js'

mountRenderer(DependencyInjectionRenderer, {
  name: 'dependency-injection',
  // The Changes scope lays out only the changed services and their context, each card whole.
  scope: {layout: 'subset', parts: 'whole'},
  accepts,
  capabilities: {changeHighlighting: 'supported', comparisonModes: ['side-by-side', 'animated', 'swipe', 'diff']},
  // The host's summary bar counts services, registrations and links, and states the facets that changed.
  nouns: declaredNouns,
  facts: dependencyInjectionFacts,
  controls: zoomControls,
  uncheckedSurfaces: {
    '.di-row-rule': "A rule between a service's registration rows, inside its card: it divides the card's body and is no relationship",
  },
})
