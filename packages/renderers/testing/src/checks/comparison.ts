// The checks of a comparison's progress, panes and diff: endpoints, steps, highlighting, status and pane marks.
import type {Checks} from './support.js'
import {diffChecks} from './comparison/diff.js'
import {endpointChecks} from './comparison/endpoints.js'
import {paneChecks} from './comparison/panes.js'
import {statusChecks} from './comparison/status.js'
import {stepChecks} from './comparison/steps.js'
import {shownChecks} from './comparison/shown.js'
import {legibleChecks} from './comparison/legible.js'

export const comparisonChecks: Pick<
  Checks,
  | 'neutral-endpoints'
  | 'step-holds'
  | 'highlight-scope'
  | 'diff-changes'
  | 'diff-neutral'
  | 'diff-clipping'
  | 'stable-layout'
  | 'status-text'
  | 'quiet-endpoints'
  | 'pane-marks'
  | 'changes-shown'
  | 'change-values'
> = {...endpointChecks, ...stepChecks, ...diffChecks, ...statusChecks, ...paneChecks, ...shownChecks, ...legibleChecks}
