// The label runs a graph canvas draws its cards' labels in: the renderer's, else as the extraction declares them.
import {useMemo} from 'react'
import {rowLabelRuns} from '../../label-runs.js'
import type {GraphCanvasProps} from './props.js'

/**
 * Each card's label runs (`GraphCanvasProps.labelRuns`): the renderer's when it gives its own, else as the extraction
 * declares them (`rowLabelRuns`) across the whole document, so a card's font is the same in every view of it.
 */
export function useLabelRuns(props: Pick<GraphCanvasProps, 'labelRuns' | 'model' | 'scope'>): GraphCanvasProps['labelRuns'] {
  const document = props.scope?.all ?? props.model
  const declared = useMemo(() => rowLabelRuns(document), [document])
  return props.labelRuns ?? declared
}
