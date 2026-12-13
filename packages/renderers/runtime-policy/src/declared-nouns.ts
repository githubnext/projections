import type {DeclaredNouns} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * The runtime-policy renderer's words for the kinds tetragon-policies emits: the probes and subjects a policy's hooks
 * attach to and match are drawn and named, but no figures of the summary bar; the relationships are structure.
 */
export const declaredNouns = {
  policy: {singular: 'policy', plural: 'policies'},
  hook: {singular: 'hook', plural: 'hooks'},
  selector: {singular: 'rule', plural: 'rules'},
  workload: {singular: 'workload', plural: 'workloads'},
  kernel: {singular: 'kernel profile', plural: 'kernel profiles'},
  agent: {singular: 'agent configuration', plural: 'agent configurations'},
  probe: {singular: 'probe', plural: 'probes', summary: false},
  subject: {singular: 'subject', plural: 'subjects', summary: false},
  attaches: false,
  covers: false,
  declares: false,
  filters: false,
  'applies-to': false,
  matches: false,
  excludes: false,
} as const satisfies DeclaredNouns
