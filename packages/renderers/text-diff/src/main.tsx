import '@githubnext/projections-renderer-kit/react.css'
import './styles.css'
import {mountRenderer} from '@githubnext/projections-renderer-kit/react'
import {TextDiffView} from './view.js'
import {accepts} from './accepts.js'
import {textDiffFacts} from './summary.js'
import {declaredNouns} from './declared-nouns.js'

mountRenderer(TextDiffView, {
  name: 'text-diff',
  accepts,
  capabilities: {changeHighlighting: 'supported', comparisonModes: ['diff'], changesScope: true},
  nouns: declaredNouns,
  facts: textDiffFacts,
})
