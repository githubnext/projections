import {boundaryNouns, type ComparisonModel, type SummaryNouns} from '@githubnext/projections-renderer-kit'
import {boundaryKindsOf} from './boundary-kinds.js'

/**
 * Containment is drawn as boundaries, so it is no figure of the summary bar, which counts the components by kind; nor
 * are the containers that are only boundaries round them (see `boundaryNouns`, `boundaryKindsOf`). This refines the
 * graph renderers' `declaredNouns`, which word every kind.
 */
export const architectureNouns = (model: ComparisonModel): SummaryNouns => ({
  contains: false,
  ...boundaryNouns(model, boundaryKindsOf(model)),
})
