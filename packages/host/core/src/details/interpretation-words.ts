// The built-in comparators' interpretations of a change, as a change's details tag them.

/**
 * The words for each interpretation the built-in comparators record (`metadata.runtimePolicy.interpretations`,
 * `metadata.agenticWorkflows.interpretations`), written out. Any other name is tagged as written.
 */
export const interpretationWords: Readonly<Record<string, string>> = {
  // runtime-policy
  'newly-enforced': 'Newly enforced',
  'enforcement-removed': 'Enforcement removed',
  'enforcement-elided': 'Enforcement elided',
  'scope-broadened': 'Scope broadened',
  'scope-narrowed': 'Scope narrowed',
  'scope-changed': 'Scope changed',
  'mode-changed': 'Mode changed',
  'warning-added': 'Warning added',
  'agent-changed': 'Agent changed',
  'nodes-changed': 'Nodes changed',
  'coverage-lost': 'Coverage lost',
  'newly-covered': 'Newly covered',
  'newly-observed': 'Newly observed',
  'observation-removed': 'Observation removed',
  'action-changed': 'Action changed',
  'binaries-changed': 'Binaries changed',
  'capture-changed': 'Capture changed',
  'condition-changed': 'Condition changed',
  'policy-added': 'Policy added',
  'policy-removed': 'Policy removed',
  // agentic-workflows
  'bash-narrowed': 'Bash narrowed',
  'bash-widened': 'Bash widened',
  'budget-lowered': 'Budget lowered',
  'budget-raised': 'Budget raised',
  'engine-changed': 'Engine changed',
  'gate-added': 'Gate added',
  'gate-removed': 'Gate removed',
  'group-changed': 'Group changed',
  'loads-changed': 'Loads changed',
  'lock-current': 'Lock current',
  'lock-stale': 'Lock stale',
  'network-narrowed': 'Network narrowed',
  'network-widened': 'Network widened',
  'outputs-narrowed': 'Outputs narrowed',
  'outputs-widened': 'Outputs widened',
  'permissions-narrowed': 'Permissions narrowed',
  'permissions-widened': 'Permissions widened',
  'repos-narrowed': 'Repos narrowed',
  'repos-widened': 'Repos widened',
  'secrets-added': 'Secrets added',
  'secrets-removed': 'Secrets removed',
  'strict-disabled': 'Strict disabled',
  'strict-enabled': 'Strict enabled',
  'tools-narrowed': 'Tools narrowed',
  'tools-widened': 'Tools widened',
  'triggers-changed': 'Triggers changed',
  'triggers-narrowed': 'Triggers narrowed',
  'triggers-widened': 'Triggers widened',
  'unrecognized-field': 'Unrecognized field',
  'workflow-added': 'Workflow added',
  'workflow-removed': 'Workflow removed',
}

/** An interpretation's words (`interpretationWords`), else its name as written. */
export const interpretationText = (name: string): string =>
  Object.hasOwn(interpretationWords, name) ? (interpretationWords[name] ?? name) : name
