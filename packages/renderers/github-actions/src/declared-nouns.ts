import type {DeclaredNouns} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * The GitHub Actions renderer's words for the kinds github-actions-jobs emits: jobs, and the workflow's trigger, drawn
 * and named but no figure of the summary bar.
 */
export const declaredNouns = {
  job: {singular: 'job', plural: 'jobs'},
  trigger: {singular: 'trigger', plural: 'triggers', summary: false},
  'relationships:precedes': {singular: 'need', plural: 'needs'},
  'relationships:triggers': false,
} as const satisfies DeclaredNouns
