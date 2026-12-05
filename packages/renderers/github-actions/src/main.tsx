import '@githubnext/projections-renderer-kit/react.css'
import './styles.css'
import {zoomControls} from '@githubnext/projections-renderer-kit'
import {mountRenderer} from '@githubnext/projections-renderer-kit/react'
import {subjectNoun, WorkflowView} from './view.js'
import {workflowFacts, workflowNouns} from './summary.js'
import {accepts} from './accepts.js'

mountRenderer(WorkflowView, {
  name: 'github-actions',
  accepts,
  capabilities: {changeHighlighting: 'supported', comparisonModes: ['side-by-side', 'diff']},
  controls: zoomControls,
  // The host's summary bar counts jobs and their needs, and how many runs the matrices start.
  nouns: workflowNouns,
  facts: workflowFacts,
  // A revision without the workflow says it isn't added yet, or was removed, rather than that it declares no jobs.
  subjectNoun,
})
