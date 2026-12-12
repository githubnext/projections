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
    theme: page?.colorMode ?? null,
    width: positive(page?.width) ?? null,
    height: positive(page?.height) ?? null,
    definitionRevision: facts.definitionRevision ?? null,
    surface: `the "${facts.title}" tab`,
  }
}

/** How tool notes read when no projection tab is open. */
export const noTab = {missing: 'no projection tab is open', suggested: 'no projection tab is open'}
