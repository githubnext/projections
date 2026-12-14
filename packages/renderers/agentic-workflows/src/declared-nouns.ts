import type {DeclaredNouns} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * The agentic-workflows renderer's words for every kind it draws (github-agentic-workflows' workflows and their
 * groups), and `false` for its structure.
 */
export const declaredNouns = {
  workflow: {singular: 'workflow', plural: 'workflows'},
  group: {singular: 'group', plural: 'groups'},
  'relationships:dispatches': {singular: 'dispatch', plural: 'dispatches'},
  contains: false,
} as const satisfies DeclaredNouns
