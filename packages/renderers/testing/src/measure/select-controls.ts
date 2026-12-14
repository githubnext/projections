// Controls that select an item and still take keyboard focus.
import {describe, visible} from './paint.js'
import {hoverPaintLimits, quotedName} from '../constants.js'

const candidates = '[aria-pressed], [data-projections-select], button[data-entity-id], [role="button"][data-entity-id]'

/**
 * Controls in the tab order that select an item: those that say whether it is selected (`aria-pressed`), those marked
 * as selecting (`data-projections-select`), and buttons that are the item themselves, in the tab order (a `tabIndex` of 0
 * or more and not disabled), whatever ARIA says. A control that is its own action (a toggle, a choice of revision) is
 * marked `data-projections-action` and passed by, as are inert and unseen ones. In a view where nothing can be
 * selected, there should be none.
 */
export function focusableSelectControls(): string[] {
  return [...document.querySelectorAll<HTMLElement | SVGElement>(candidates)]
    .filter(
      element =>
        element.tabIndex >= 0 &&
        !element.matches(':disabled') &&
        !element.closest('[data-projections-action], [inert]') &&
        visible(element),
    )
    .map(element => {
      const name = element.getAttribute('aria-label') ?? element.textContent.trim().replaceAll(/\s+/gu, ' ')
      return `${describe(element)}${name ? ` "${name.slice(0, quotedName)}"` : ''}`
    })
}

const hoverAttribute = 'data-projections-probe-hover'

/** Whether a rule holds rules of its own (`@media`, `@supports`, `@layer` and the like), found by shape. */
const isGrouping = (rule: CSSRule): rule is CSSGroupingRule => 'cssRules' in rule && 'insertRule' in rule && !(rule instanceof CSSStyleRule)

/** The rule lists of the document's stylesheets that can be read, grouping rules' included. */
function ruleLists(): (CSSStyleSheet | CSSGroupingRule)[] {
  const lists: (CSSStyleSheet | CSSGroupingRule)[] = []
  const visit = (owner: CSSStyleSheet | CSSGroupingRule) => {
    // Read first: a stylesheet from another origin throws here, and is left out.
    const rules = owner.cssRules
    lists.push(owner)
    for (const rule of rules) {
      if (isGrouping(rule)) visit(rule)
      else if (rule instanceof CSSImportRule && rule.styleSheet) {
        try {
          visit(rule.styleSheet)
        } catch {
          // An imported stylesheet from another origin can't be read.
        }
      }
    }
  }
  for (const sheet of [...document.styleSheets, ...((document.adoptedStyleSheets as CSSStyleSheet[] | undefined) ?? [])]) {
    try {
      visit(sheet)
    } catch {
      // A stylesheet from another origin can't be read.
    }
  }
  return lists
}

/**
 * Emulates the pointer: each `:hover` rule gets a copy right after it, in the same list, that matches `hoverAttribute`
 * instead, so the copy keeps the original's place in the cascade (a later rule that overrides it still does). Returns
 * a function that removes the copies.
 */
function emulateHover(): () => void {
  const lists = ruleLists()
  for (const list of lists) {
    for (let index = list.cssRules.length - 1; index >= 0; index--) {
      const rule = list.cssRules[index]
      if (rule instanceof CSSStyleRule && rule.selectorText.includes(':hover')) {
        try {
          list.insertRule(`${rule.selectorText.replaceAll(':hover', `[${hoverAttribute}]`)} { ${rule.style.cssText} }`, index + 1)
        } catch {
          // A selector the copy can't parse is left out.
        }
      }
    }
  }
  return () => {
    for (const list of lists) {
      for (let index = list.cssRules.length - 1; index >= 0; index--) {
        const rule = list.cssRules[index]
        if (rule instanceof CSSStyleRule && rule.selectorText.includes(hoverAttribute)) list.deleteRule(index)
      }
    }
  }
}

/** Whether an element is still a control a person can act on: in the tab order and not disabled, natively or by ARIA. */
const actionable = (element: Element) =>
  (element instanceof HTMLElement || element instanceof SVGElement) &&
  element.tabIndex >= 0 &&
  !element.matches(':disabled, [aria-disabled="true"]')

/** What hover can change on an element: whether it shows, an outline that is drawn, a shadow, a tint, an underline, a stroke or fill. */
function paintOf(element: Element): string {
  const style = getComputedStyle(element)
  // An outline that isn't drawn paints nothing, whatever color it would take.
  const outline =
    style.outlineStyle === 'none' || Number.parseFloat(style.outlineWidth) === 0
      ? 'none'
      : `${style.outlineStyle} ${style.outlineWidth} ${style.outlineColor}`
  const box = `${style.display} ${style.visibility} ${style.opacity} ${outline} ${style.boxShadow} ${style.backgroundColor} ${style.backgroundImage} ${style.textDecorationLine} ${style.textDecorationColor}`
  return element instanceof SVGElement ? `${box} ${style.stroke} ${style.strokeWidth} ${style.fill}` : box
}

/**
 * How an item is painted, element by element, leaving out the controls in it that can still be acted on (a fold, a
 * group's expander): their hover is theirs to show.
 */
function itemPaint(item: Element): [Element, string][] {
  return [item, ...item.querySelectorAll('*')]
    .filter(element => {
      for (let cursor: Element | null = element; cursor; cursor = cursor === item ? null : cursor.parentElement) {
        if (actionable(cursor)) return false
      }
      return true
    })
    .map(element => [element, paintOf(element)])
}

/** The first element whose paint differs between two readings of an item, and how; undefined when none does. */
function paintChange(before: [Element, string][], after: [Element, string][]): string | undefined {
  const index = before.findIndex(([, paint], at) => after[at]?.[1] !== paint)
  const changed = before[index]
  if (!changed) return undefined
  return `${describe(changed[0])} from "${changed[1]}" to "${after[index]?.[1] ?? ''}"`
}

/** Where a pointer over an item lands: the item, and the controls and nested items in it, at most `max` of them. */
function pointerTargets(unit: Element, max: number): Element[] {
  const inner = [...unit.querySelectorAll('button, [role="button"], [data-entity-id], [aria-disabled]')].filter(
    element => visible(element) && !actionable(element),
  )
  return [unit, ...inner.slice(0, max - 1)]
}

/**
 * Items whose paint changes when the pointer is over them or over a control or nested item in them (a ring, a tint, an
 * underline), as a person hovering or tapping them would see, apart from controls that can still be acted on. The
 * pointer is emulated (`emulateHover`): every `:hover` rule in the document applies to the pointer's target and its
 * ancestors through an attribute, so it runs in any browser without moving the mouse. In a view where nothing can be
 * selected, there should be none.
 */
export function hoverPaint(max: number = hoverPaintLimits.items, targets: number = hoverPaintLimits.targets): string[] {
  const style = document.createElement('style')
  // Without transitions, so the hovered paint is read at once rather than partway there.
  style.textContent = '*, *::before, *::after { transition: none !important; }'
  document.head.append(style)
  const restore = emulateHover()
  const changed: string[] = []
  try {
    // Every ring unit: a top-level item, a nested item marked as a unit of its own, and a marked ring item.
    const units = [...document.querySelectorAll('[data-entity-id], [data-projections-ring-item]')].filter(
      element =>
        (!element.parentElement?.closest('[data-entity-id]') || element.matches('[data-projections-unit], [data-projections-ring-item]')) &&
        visible(element) &&
        !actionable(element),
    )
    for (const unit of units.slice(0, max)) {
      const before = itemPaint(unit)
      for (const target of pointerTargets(unit, targets)) {
        const path: Element[] = []
        for (let element: Element | null = target; element; element = element.parentElement) path.push(element)
        for (const element of path) element.setAttribute(hoverAttribute, '')
        const change = paintChange(before, itemPaint(unit))
        for (const element of path) element.removeAttribute(hoverAttribute)
        if (change) {
          changed.push(`${target === unit ? describe(unit) : `${describe(target)} in ${describe(unit)}`} (it paints ${change})`)
          break
        }
      }
    }
  } finally {
    restore()
    style.remove()
  }
  return changed
}
