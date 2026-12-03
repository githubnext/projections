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

/** The document's `:hover` rules, rewritten to match `hoverAttribute` instead, for the media that apply now. */
function hoverRules(): string[] {
  const rules: string[] = []
  const visit = (list: CSSRuleList) => {
    for (const rule of list) {
      if (rule instanceof CSSStyleRule && rule.selectorText.includes(':hover')) {
        rules.push(`${rule.selectorText.replaceAll(':hover', `[${hoverAttribute}]`)} { ${rule.style.cssText} }`)
      } else if (rule instanceof CSSMediaRule) {
        if (matchMedia(rule.conditionText).matches) visit(rule.cssRules)
      } else if (rule instanceof CSSGroupingRule) visit(rule.cssRules)
    }
  }
  for (const sheet of [...document.styleSheets, ...document.adoptedStyleSheets]) {
    try {
      visit(sheet.cssRules)
    } catch {
      // A stylesheet from another origin can't be read.
    }
  }
  return rules
}

/** What a ring paints on an element: an HTML outline or shadow, or the stroke of its SVG edge shapes. */
function ringPaint(element: Element): string {
  const style = getComputedStyle(element)
  const own = element instanceof SVGElement ? '' : `${style.outlineStyle} ${style.outlineWidth} ${style.outlineColor} ${style.boxShadow}`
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
 * pointer is emulated: every `:hover` rule in the document is applied to the item and its ancestors through an
 * attribute, so it runs in any browser without moving the mouse. In a view where nothing can be selected, there should
 * be none.
 */
export function hoverRings(max = 40): string[] {
  const style = document.createElement('style')
  // Without transitions, so the hovered paint is read at once rather than partway there.
  style.textContent = ['*, *::before, *::after { transition: none !important; }', ...hoverRules()].join('\n')
  document.head.append(style)
  const ringed: string[] = []
  try {
    const items = [...document.querySelectorAll('[data-entity-id]')].filter(
      element => !element.parentElement?.closest('[data-entity-id]') && visible(element),
    )
    for (const item of items.slice(0, max)) {
      const path: Element[] = []
      for (let element: Element | null = item; element; element = element.parentElement) path.push(element)
      const before = ringPaint(item)
      for (const element of path) element.setAttribute(hoverAttribute, '')
      const after = ringPaint(item)
      for (const element of path) element.removeAttribute(hoverAttribute)
      if (after !== before) ringed.push(describe(item))
    }
  } finally {
    style.remove()
  }
  return ringed
}
