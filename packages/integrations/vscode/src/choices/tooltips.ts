import type {Choice, RepositoryFacts} from './model.ts'
import {unavailableReason} from './resolve.ts'
import {choiceDetail, choiceMeaning, choiceName} from './names.ts'
import {escapeMarkdown} from './recent.ts'

/** What clicking a choice does, as its tooltip ends: nothing when it isn't available here (and why), else shows it in every tab. */
function clickText(reason: string | undefined, selected: boolean | undefined): string {
  if (reason) return `Not available here: ${escapeMarkdown(reason)}.`
  return selected ? 'Every projection tab shows this, unless it is pinned.' : 'Click to show this in every projection tab.'
}

/** A choice row's tooltip: its name, its span with real ref names and its size, what it means, and what a click does. */
export function choiceTooltip(
  choice: Choice,
  facts: RepositoryFacts,
  options: {
    detail?: string | undefined
    selected?: boolean
  } = {},
): string {
  const reason = unavailableReason(choice, facts)
  const detail = options.detail ?? choiceDetail(choice, facts)
  return [
    `**${escapeMarkdown(choiceName(choice, facts))}**${detail ? ` · ${escapeMarkdown(detail)}` : ''}`,
    '',
    choiceMeaning(choice, facts),
    '',
    clickText(reason, options.selected),
  ].join('\n')
}
