// Hover, anchors, scroll mirroring, the host's filter and annotation badges for a renderer's DOM (`interactions/`).
export {
  hoveredAttribute,
  unitAttribute,
  filteredAttribute,
  annotationAnchorAttribute,
  annotationAnchors,
  annotationAtAttribute,
  scrollAttribute,
  annotatedAttribute,
  annotationAttribute,
  pulseAttribute,
  hostScrollEvent,
  selectionAttribute,
} from './interactions/attributes.js'
export type {AnnotationAnchor} from './interactions/attributes.js'
export {entityAliasesAttribute} from './entity-aliases.js'
export {annotationName} from './interactions/names.js'
export {interactionCapabilities, connectInteractions} from './interactions/connect.js'
export type {InteractionOptions, InteractionController} from './interactions/connect.js'
