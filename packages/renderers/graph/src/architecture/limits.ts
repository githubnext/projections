// How many components an architecture draws before its unchanged boundaries collapse.
import type {ComparisonModel} from '@githubnext/projections-renderer-kit'
import {collapseAbove, oneRevisionCollapseAbove} from '../constants.js'
export {collapseAbove, kindFoldMinimum, listedKindFoldMinimum, oneRevisionCollapseAbove} from '../constants.js'

/** The most components a document draws before its unchanged boundaries collapse: one revision's limit, or a comparison's. */
export const collapseLimit = (mode: ComparisonModel['mode']) => (mode === 'extraction' ? oneRevisionCollapseAbove : collapseAbove)
