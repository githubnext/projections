// Controls drawn in a still image, where nothing can be pressed.
import {describe, visible} from './paint.js'
import {listensForClicks} from './click-listeners.js'
import {quotedName} from '../constants.js'

/**
 * What only acts: marked as a control (`data-projections-control`, as the kit marks the controls it draws), its own
 * action rather than selection (`data-projections-action`), one that opens or expands something, or a native control.
 */
const controls = [
  '[data-projections-control]',
  '[data-projections-action]',
  '[aria-expanded]',
  '[aria-haspopup]',
  'button',
  '[role="button"]',
  'a[href]',
  'summary',
  'input',
  'select',
  'textarea',
].join(', ')

/** An item drawn as its own button, which a still shows as the item it is: its card, row or value, never a control. */
const item = '[data-entity-id], [aria-pressed], [data-projections-select]'

/** How a control was found: by its markup, or by what it does though nothing marks it one. */
type Behaviour = 'click listener' | 'pointer cursor'

/**
 * Whether the element sets a pointer cursor itself, though its parent's is one too: with the parent's cursor set to
 * `auto` for the moment (inline, `!important`, then as it was), the element's is still a pointer.
 */
function declaresPointer(element: HTMLElement | SVGElement, parent: HTMLElement): boolean {
  const value = parent.style.getPropertyValue('cursor')
  const priority = parent.style.getPropertyPriority('cursor')
  parent.style.setProperty('cursor', 'auto', 'important')
  const declared = getComputedStyle(element).cursor === 'pointer'
  if (value) parent.style.setProperty('cursor', value, priority)
  else parent.style.removeProperty('cursor')
  return declared
}

/**
 * The element's own pointer cursor, rather than one it inherits from its parent: it says the element can be pressed.
 * Inside a parent whose pointer it would inherit (an item, or what holds items), one it sets itself counts too, such as
 * an expander's.
 */
function ownPointer(element: HTMLElement | SVGElement, cursors: Map<Element, string>): boolean {
  const cursor = (of: Element) => {
    let value = cursors.get(of)
    if (value === undefined) {
      value = getComputedStyle(of).cursor
      cursors.set(of, value)
    }
    return value
  }
  if (cursor(element) !== 'pointer') return false
  const parent = element.parentElement
  if (parent === null || cursor(parent) !== 'pointer') return true
  return declaresPointer(element, parent)
}

/**
 * Elements that behave as a control though nothing marks them one: a click listener of their own, or a pointer cursor
 * they don't inherit. An item, and an element that holds items (a background whose click clears the selection), is
 * passed by, and so is anything inert, unseen, or inside a control already found (`marked` by its markup, or by its
 * behaviour). What an item drawn as its own button holds is looked at like the rest, so an expander in it is found.
 */
function behavingControls(marked: ReadonlySet<Element>): [HTMLElement | SVGElement, Behaviour][] {
  const cursors = new Map<Element, string>()
  const found: [HTMLElement | SVGElement, Behaviour][] = []
  const kept = new Set<Element>()
  for (const element of document.body.querySelectorAll<HTMLElement | SVGElement>('*')) {
    if (element.matches(item) || element.matches(controls)) continue
    // Document order: an ancestor found already stands for what is inside it.
    let ancestor = element.parentElement
    while (ancestor !== null && !kept.has(ancestor) && !marked.has(ancestor)) ancestor = ancestor.parentElement
    if (ancestor !== null) continue
    const behaviour = behaviourOf(element, cursors)
    if (behaviour === undefined || element.querySelector(item) !== null) continue
    if (element.closest('[inert]') || !visible(element)) continue
    kept.add(element)
    found.push([element, behaviour])
  }
  return found
}

/**
 * What makes an element behave as a control, if anything does. A click listener inside an item is how a part selects
 * its item, such as a row as wide as its card; a pointer cursor there is still a control's.
 */
function behaviourOf(element: HTMLElement | SVGElement, cursors: Map<Element, string>): Behaviour | undefined {
  if (listensForClicks(element) && element.closest(item) === null) return 'click listener'
  if (ownPointer(element, cursors)) return 'pointer cursor'
  return undefined
}

/** The element as a finding names it: its tag, classes and entity, and its accessible name or text. */
function named(element: Element): string {
  const name = element.getAttribute('aria-label') ?? element.getAttribute('title') ?? element.textContent.trim().replaceAll(/\s+/gu, ' ')
  return `${describe(element)}${name ? ` "${name.slice(0, quotedName)}"` : ''}`
}

/**
 * The controls a frame draws that a person could only act on, which a still image shouldn't show: anything marked
 * `data-projections-control` or `data-projections-action`, anything that opens or expands something (`aria-expanded`,
 * `aria-haspopup`), native controls (buttons, links, form fields), apart from an item drawn as its own button that
 * opens nothing, and anything else that behaves as a control (`behavingControls`): a click listener of its own or a
 * pointer cursor. Inert and unseen ones are passed by. In a static medium (`RendererEnvironment.medium`), there should
 * be none.
 */
export function stillControls(): string[] {
  const marked = [...document.querySelectorAll<HTMLElement | SVGElement>(controls)].filter(element => {
    if (element.closest('[inert]') || !visible(element)) return false
    const opens = element.matches('[data-projections-control], [data-projections-action], [aria-expanded], [aria-haspopup]')
    return opens || !element.matches(item)
  })
  const behaving = behavingControls(new Set(marked)).map(([element, behaviour]) => `${named(element)} (a ${behaviour})`)
  return [...marked.map(named), ...behaving]
}
