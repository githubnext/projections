import type {DeclaredNouns} from '@githubnext/projections-renderer-sdk/protocol'

/** The text-diff renderer's words for the kind command-output emits. */
export const declaredNouns = {
  output: {singular: 'output', plural: 'outputs'},
} as const satisfies DeclaredNouns
