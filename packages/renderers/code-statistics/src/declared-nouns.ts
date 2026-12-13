import type {DeclaredNouns} from '@githubnext/projections-renderer-sdk/protocol'

/** The code-statistics renderer's words for the kind it draws: code-statistics' languages. */
export const declaredNouns = {
  language: {singular: 'language', plural: 'languages'},
} as const satisfies DeclaredNouns
