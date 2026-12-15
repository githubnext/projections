// The text of each changed value a renderer draws (probe call `changeValueTexts`), for `change-values` to read.
import {visible, visuallyHidden} from './paint.js'

// The SDK's `changedValueAttribute`, spelled out: the probe imports nothing from the SDK's presentation module.
const changedValueAttribute = 'data-projections-changed-value'

/** A part that shows a changed value: the SDK's mark, HTML's old and new text, or a kit pill's side (`data-change`). */
const valueParts = `[${changedValueAttribute}], del, ins, [data-change]`

/** A part that shows what changed, as `changedValues` counts one. */
const changedParts = `[${changedValueAttribute}], del, ins`

/** Elements whose text isn't drawn: tooltips, metadata, styles and scripts. */
const undrawn = new Set(['title', 'desc', 'metadata', 'script', 'style', 'template'])

/** The kit's change signs (`+`, `−` before a member a list gained or lost), which mark a value rather than being part of it. */
const signs = '.pk-value-sign, .pk-chip-sign'

/** The text an element draws, as one line: its text nodes in order, without what only assistive technology or a tooltip reads. */
function drawnText(part: Element): string {
  let text = ''
  const walk = (node: Node) => {
    for (const child of node.childNodes) {
      if (child.nodeType === Node.TEXT_NODE) text += child.textContent ?? ''
      else if (
        child instanceof Element &&
        !undrawn.has(child.localName) &&
        !child.matches(signs) &&
        !visuallyHidden(child, getComputedStyle(child))
      ) {
        walk(child)
      }
    }
  }
  walk(part)
  return text.replaceAll(/\s+/gu, ' ').trim()
}

/** The IDs a JSON array names; none when it is anything else. */
function idsOf(value: string | null): string[] {
  try {
    const ids: unknown = JSON.parse(value ?? '[]')
    return Array.isArray(ids) ? ids.filter((id): id is string => typeof id === 'string') : []
  } catch {
    return []
  }
}

/**
 * The items a part shows the change of: those the nearest mark around it names (`changedValueOf`, a relationship's
 * line drawn on the card it points to), else the item it is drawn in (`data-entity-id`); none outside any.
 */
function ownersOf(part: Element): string[] {
  const named = idsOf(part.closest(`[${changedValueAttribute}]`)?.getAttribute(changedValueAttribute) ?? null)
  if (named.length) return named
  const id = part.closest('[data-entity-id]')?.getAttribute('data-entity-id')
  return id ? [id] : []
}

/**
 * Each changed value drawn and visible: the innermost part that shows one (an `<ins>`, a kit pill's side, an element
 * marked `data-projections-changed-value`) with visible text, inside or as a part that shows what changed, and the
 * items it shows the change of (`ownersOf`).
 */
export function changeValueTexts(): {ids: string[]; text: string}[] {
  const parts = [...document.querySelectorAll(valueParts)].filter(part => part.closest(changedParts) !== null)
  return parts.flatMap(part => {
    // The innermost: a part holding another shows that one's value.
    if (part.querySelector(valueParts) !== null || !visible(part)) return []
    for (let node: Element | null = part; node; node = node.parentElement) {
      if (visuallyHidden(node, getComputedStyle(node))) return []
    }
    const text = drawnText(part)
    return text ? [{ids: ownersOf(part), text}] : []
  })
}
