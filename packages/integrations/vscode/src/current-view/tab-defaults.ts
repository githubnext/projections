import {resolved, type TabFacts} from './types.ts'

/**
 * What a projection tab shows, as the CLI's one tool-defaults pass reads a view (`tools/defaults`, the shape the
 * viewer's `control/defaults` carries): its projection, choice, pair, definition and how its page presents it, and how
 * notes name it. The CLI decides what each tool takes from it, and says so.
 */
export function tabView(facts: TabFacts): Record<string, unknown> {
  const page = facts.page
  const positive = (value: number | undefined) => (value !== undefined && value !== 0 ? value : undefined)
  return {
    projection: facts.projection,
    title: facts.title,
    compared: `${facts.choice.name}${facts.pinned ? ', pinned to the tab' : ''}`,
    pair: facts.after ? {before: facts.before ? resolved(facts.before) : null, after: resolved(facts.after)} : null,
    parts: facts.parts ?? null,
    mode: page?.mode ?? null,
    progress: page?.progress ?? null,
    colorMode: page?.colorMode ?? null,
    width: positive(page?.width) ?? null,
    height: positive(page?.height) ?? null,
    definitionRevision: facts.definitionRevision ?? null,
    surface: `the "${facts.title}" tab`,
  }
}

/** The tools whose omitted projection (and revisions) come from the projection tab the person is looking at. */
const viewDefaulted = new Set(['compare', 'check', 'test', 'open_projection', 'set_part', 'screenshot', 'describe_part'])

/**
 * Whether a tool takes anything from the tab the person is looking at. A saved document is its own projection, and
 * opens without the repository: nothing to take, so no backend is asked (outside Git there is none).
 */
export function takesViewDefaults(name: string, input: Record<string, unknown>): boolean {
  if (name === 'open_projection' && typeof input.document === 'string') return false
  return viewDefaulted.has(name)
}

/** How tool notes read when no projection tab is open. */
export const noTab = {missing: 'no projection tab is open', suggested: 'no projection tab is open'}
