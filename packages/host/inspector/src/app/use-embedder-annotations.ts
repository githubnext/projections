import {useSyncExternalStore} from 'react'
import type {AnnotationActivation, TargetAnnotation} from '@githubnext/projections-host'
import {noop} from '../noop.js'
import {useInspectorHost} from '../host.js'

const unannotated: readonly TargetAnnotation[] = []
const noAnnotations = () => unannotated
const noSubscription = () => noop

/** The presented view's props for the embedding host's markers (`InspectorHost.annotations`), following them. */
export function useEmbedderAnnotations(): {
  annotations?: readonly TargetAnnotation[]
  onAnnotationActivate?: (activation: AnnotationActivation) => void
} {
  const given = useInspectorHost().annotations
  const annotations = useSyncExternalStore(given?.subscribe ?? noSubscription, given?.get ?? noAnnotations, given?.get ?? noAnnotations)
  if (!given) return {}
  return given.onActivate ? {annotations, onAnnotationActivate: given.onActivate} : {annotations}
}
