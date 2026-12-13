import type {DeclaredNouns} from '@githubnext/projections-renderer-sdk/protocol'

/** The gallery's words for the kinds renderer-scenarios emits: scenario documents and their scenarios. */
export const declaredNouns = {
  scenarios: {singular: 'scenario set', plural: 'scenario sets'},
  scenario: {singular: 'scenario', plural: 'scenarios'},
  contains: false,
} as const satisfies DeclaredNouns
