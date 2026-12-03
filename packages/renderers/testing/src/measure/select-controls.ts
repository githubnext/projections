// Controls that select an item and still take keyboard focus.
import {describe, visible} from './paint.js'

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
      return `${describe(element)}${name ? ` "${name.slice(0, 60)}"` : ''}`
    })
}

const hoverAttribute = 'data-projections-probe-hover'

/** The rule lists of the document's stylesheets that can be read, grouping rules' included. */
function ruleLists(): (CSSStyleSheet | CSSGroupingRule)[] {
  const lists: (CSSStyleSheet | CSSGroupingRule)[] = []
  const visit = (owner: CSSStyleSheet | CSSGroupingRule) => {
    lists.push(owner)
    for (const rule of owner.cssRules) if (rule instanceof CSSGroupingRule) visit(rule)
  }
  for (const sheet of [...document.styleSheets, ...document.adoptedStyleSheets]) {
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

/** What a ring paints on an element: an HTML outline or shadow, or the stroke of its SVG edge shapes. */
function ringPaint(element: Element): string {
  const style = getComputedStyle(element)
  // An outline that isn't drawn paints nothing, whatever color it would take.
  const outline =
    style.outlineStyle === 'none' || Number.parseFloat(style.outlineWidth) === 0
      ? 'none'
      : `${style.outlineStyle} ${style.outlineWidth} ${style.outlineColor}`
  const own = element instanceof SVGElement ? '' : `${outline} ${style.boxShadow}`
  const edges = [element, ...element.querySelectorAll('[data-projections-edge]')]
    .filter(edge => edge instanceof SVGElement && edge.hasAttribute('data-projections-edge'))
    .map(edge => {
      const paint = getComputedStyle(edge)
      return `${paint.stroke} ${paint.strokeWidth} ${paint.fill}`
    })
  return [own, ...edges].join('|')
}

/**
 * Items that change their ring when the pointer is over them, as a person hovering or tapping them would see. The
 * pointer is emulated (`emulateHover`): every `:hover` rule in the document applies to the item and its ancestors through an
 * attribute, so it runs in any browser without moving the mouse. In a view where nothing can be selected, there should
 * be none.
 */
export function hoverRings(max = 40): string[] {
  const style = document.createElement('style')
  // Without transitions, so the hovered paint is read at once rather than partway there.
  style.textContent = '*, *::before, *::after { transition: none !important; }'
  document.head.append(style)
  const restore = emulateHover()
  const ringed: string[] = []
  try {
    // Every ring unit: a top-level item, a nested item marked as a unit of its own, and a marked ring item.
    const units = [
      ...document.querySelectorAll(
        '[data-entity-id]:not([data-entity-id] *), [data-entity-id][data-projections-unit], [data-projections-ring-item]',
      ),
    ].filter(element => visible(element))
    for (const unit of units.slice(0, max)) {
      const path: Element[] = []
      for (let element: Element | null = unit; element; element = element.parentElement) path.push(element)
      const before = ringPaint(unit)
      for (const element of path) element.setAttribute(hoverAttribute, '')
      const after = ringPaint(unit)
      for (const element of path) element.removeAttribute(hoverAttribute)
      if (after !== before) ringed.push(describe(unit))
    }
  } finally {
    restore()
    style.remove()
  }
  return ringed
}
