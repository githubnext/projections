// Entities as drawn: samples, texts, fonts, the content's top and legends.
import type {ContentTop, EntitySample, EntityText, IdentifierMeasurement} from '../types.js'
import {canvasContext, visuallyHidden, effectiveOpacity, visible, describe, paintOf} from './paint.js'

/** Every visible entity element, as painted. */
export function entitySamples(root: Element = document.body): EntitySample[] {
  const seen = new Map<string, number>()
  const samples: EntitySample[] = []
  for (const element of root.querySelectorAll('[data-entity-id]')) {
    if (!visible(element)) continue
    const id = element.getAttribute('data-entity-id') ?? ''
    const count = seen.get(id) ?? 0
    seen.set(id, count + 1)
    const box = element.getBoundingClientRect()
    const round = (value: number) => Math.round(value * 2) / 2
    samples.push({
      key: count ? `${id}#${count}` : id,
      id,
      box: [round(box.left), round(box.top), round(box.width), round(box.height)],
      opacity: Math.round(effectiveOpacity(element) * 100) / 100,
      ...paintOf(element),
      status: statusTexts(element),
      parts: [...new Set([...element.querySelectorAll('[data-entity-id]')].map(part => part.getAttribute('data-entity-id')!))],
      aliases: aliasesOf(element),
    })
  }
  return samples
}

/** An element's `data-entity-aliases`, the SDK's JSON array of IDs; none when absent or unreadable. */
function aliasesOf(element: Element): string[] {
  try {
    const aliases: unknown = JSON.parse(element.getAttribute('data-entity-aliases') ?? '[]')
    return Array.isArray(aliases) ? aliases.filter((alias): alias is string => typeof alias === 'string') : []
  } catch {
    return []
  }
}

/** Parts that state a change's status: the kit's status words (`data-change-status`), badges, status lines and tabs. */
const statusMarks = '[data-change-status], .badge, .pk-status-text, .pk-status-tab, .pk-svg-status, .pk-change-status'

/**
 * The visible text of each status part of an entity element, outermost parts only and not its nested entities'. The
 * element itself is never one, whatever its class: its text is its name; nor is a nested entity.
 */
function statusTexts(element: Element): string[] {
  return statusParts(element)
    .map(part => paintOf(part).text)
    .filter(text => text !== '')
}

/** An entity element's status parts, outermost only and not its nested entities', that aren't for assistive technology. */
function statusParts(element: Element): Element[] {
  return [...element.querySelectorAll(statusMarks)].filter(
    part =>
      !part.hasAttribute('data-entity-id') &&
      part.parentElement?.closest(`${statusMarks}, [data-entity-id]`) === element &&
      !hiddenWithin(part, element),
  )
}

/**
 * How much of an element's box shows where it is, as a fraction: its box cut to every box around it that clips or
 * scrolls its overflow (at that box's padding edge). The page's own scrolling is the reader's, so the viewport doesn't
 * cut.
 */
function shown(element: Element): number {
  const box = element.getBoundingClientRect()
  let [left, top, right, bottom] = [box.left, box.top, box.right, box.bottom]
  for (let node = element.parentElement; node && node !== document.documentElement; node = node.parentElement) {
    const style = getComputedStyle(node)
    const outer = node.getBoundingClientRect()
    if (style.overflowX !== 'visible') {
      left = Math.max(left, outer.left + node.clientLeft)
      right = Math.min(right, outer.left + node.clientLeft + node.clientWidth)
    }
    if (style.overflowY !== 'visible') {
      top = Math.max(top, outer.top + node.clientTop)
      bottom = Math.min(bottom, outer.top + node.clientTop + node.clientHeight)
    }
  }
  const area = box.width * box.height
  return area > 0 ? (Math.max(0, right - left) * Math.max(0, bottom - top)) / area : 0
}

/**
 * The element that names an entity: the one holding its first run of text outside its status parts and nested entities
 * (a table row's heading, a card's title), the entity itself when that text is its own.
 */
function nameOf(element: Element, parts: readonly Element[]): Element | undefined {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const holder = node.parentElement
    if (!holder || (node.textContent ?? '').trim() === '') continue
    if (holder.closest('[data-entity-id]') === element && !parts.some(part => part.contains(holder))) return holder
  }
  return undefined
}

/** A name this much in view shows whole: a hundredth less allows for edges that fall between pixels. */
const wholeInView = 0.99
/** A status this little in view shows none of itself: a hundredth allows for an edge pixel's antialiasing. */
const noneInView = 0.01

/**
 * An entity's status texts drawn out of view while its name is wholly in view: a row whose status column was pushed past
 * the edge of the box that scrolls it. An item only partly in view (a card at a canvas's edge) is the reader's to scroll.
 */
function outOfViewStatus(element: Element): string[] {
  const parts = statusParts(element)
  const name = parts.length ? nameOf(element, parts) : undefined
  if (!name || shown(name) < wholeInView) return []
  return parts.flatMap(part => {
    const text = paintOf(part).text
    return text !== '' && shown(part) < noneInView ? [text] : []
  })
}

/** Whether a part, or anything around it up to `element`, is shown only to assistive technology (`sr-only`). */
function hiddenWithin(part: Element, element: Element): boolean {
  for (let node: Element | null = part; node && node !== element; node = node.parentElement) {
    if (visuallyHidden(node, getComputedStyle(node))) return true
  }
  return visuallyHidden(element, getComputedStyle(element))
}

/**
 * IDs of visible entities: nested ones (parts) first, then units. `selectable` leaves out those that are their own
 * action (`data-projections-action`), such as a fold that presents the items it folds and opens them when activated.
 */
export function visibleEntities(root: Element = document.body, selectable = false): string[] {
  const all = [...root.querySelectorAll('[data-entity-id]')].filter(
    element => visible(element) && !(selectable && element.closest('[data-projections-action]')),
  )
  const nested = all.filter(element => element.parentElement?.closest('[data-entity-id]'))
  return [...new Set([...nested, ...all].map(element => element.getAttribute('data-entity-id')!))]
}

/**
 * Visible identifier elements (`data-projections-identifier`) and those whose
 * computed font isn't monospace. A font is monospace when narrow and wide
 * glyphs measure the same in it, so the check needs no list of font names.
 * They are measured unhinted (`geometricPrecision`): an engine that grid-fits
 * an unhinted font without subpixel positioning, such as headless Chromium on
 * Linux, rounds each glyph's advance its own way, a pixel either side.
 */
export function identifierFonts(root: Element = document.body): IdentifierMeasurement {
  const context = canvasContext()
  const proportional: string[] = []
  let count = 0
  const rendering = context?.textRendering
  if (context) context.textRendering = 'geometricPrecision'
  for (const element of root.querySelectorAll('[data-projections-identifier]')) {
    if (!visible(element) || !element.textContent.trim()) continue
    count++
    const style = getComputedStyle(element)
    if (!context) continue
    context.font = `${style.fontStyle} ${style.fontWeight} 40px ${style.fontFamily}`
    const narrow = context.measureText('iiiiiiiiii').width,
      wide = context.measureText('MMMMMMMMMM').width
    if (Math.abs(narrow - wide) > 1 && proportional.length < 10) {
      proportional.push(`${describe(element)} "${element.textContent.trim().slice(0, 40)}" is in ${style.fontFamily}`)
    }
  }
  if (context && rendering) context.textRendering = rendering
  return {count, proportional}
}

/** The renderer kit's stage padding when the host sends no `stage-inset`, CSS px: the space content may start below the top. */
const stagePadding = 12

/**
 * Where the renderer's content starts: the top of its first visible entity
 * (`data-entity-id`), outermost SVG canvas, or region it marks as content
 * (`data-projections-content`, for content that isn't an entity, such as an
 * axis, a table head or a plan's summary). A zoomable canvas (`data-zoom`)
 * counts as a whole: it opens fitted (or at the text floor) and centres its drawing, so what it draws
 * may start below its top. Anything a renderer draws above that, such as a
 * title, schema or counts header, pushes it down. It may start the stage padding below the top, or the host's `stage-inset-top` where that is more (`allowance`).
 */
export function contentTop(root: Element = document.body): ContentTop {
  const tokens = getComputedStyle(document.documentElement)
  const inset = Number.parseFloat(tokens.getPropertyValue('--projections-stage-inset'))
  const overlaid = Number.parseFloat(tokens.getPropertyValue('--projections-stage-inset-top'))
  const allowance = Math.max(Number.isFinite(inset) && inset >= 0 ? inset : stagePadding, Number.isFinite(overlaid) ? overlaid : 0)
  let best: ContentTop = {top: Infinity, element: 'nothing', allowance}
  for (const element of root.querySelectorAll('[data-entity-id], svg, [data-projections-content], [data-zoom]')) {
    if (element instanceof SVGSVGElement && element.parentElement?.closest('svg')) continue
    if (!element.matches('[data-zoom]') && element.parentElement?.closest('[data-zoom]')) continue
    if (!visible(element) || visuallyHidden(element, getComputedStyle(element))) continue
    const box = element.getBoundingClientRect()
    if (box.height < 1 || box.width < 1) continue
    if (box.top < best.top) best = {top: Math.round(box.top * 10) / 10, element: describe(element), allowance}
  }
  return best
}

/** Every entity element's text, `aria-label`s and `title`s (its own and its descendants'), whether painted or not. */
export function entityTexts(root: Element = document.body): EntityText[] {
  return [...root.querySelectorAll('[data-entity-id]')].map(element => {
    // Text nodes one by one, so adjacent words (a name and its badge) stay separate.
    const words: string[] = []
    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) if (node.textContent?.trim()) words.push(node.textContent.trim())
    const labels = [element, ...element.querySelectorAll('*')].flatMap(node => [
      node.getAttribute('aria-label'),
      node.getAttribute('title'),
    ])
    const outOfView = outOfViewStatus(element)
    return {
      id: element.getAttribute('data-entity-id') ?? '',
      text: [...labels.filter(Boolean), ...words].join(' '),
      ...(outOfView.length ? {outOfView} : {}),
    }
  })
}

/**
 * Visible legends the renderer draws in its own frame: `data-projections-legend`, `.kind-legend`, or a region labelled
 * as a legend. An entity is content, never a legend, even when its name says legend (a file `legend.ts`).
 */
export function legends(): string[] {
  return [...document.querySelectorAll('[data-projections-legend], .kind-legend, [aria-label]')]
    .filter(
      element =>
        element.matches('[data-projections-legend], .kind-legend') ||
        (/legend/iu.test(element.getAttribute('aria-label') ?? '') && !element.closest('[data-entity-id]')),
    )
    .filter(element => !element.parentElement?.closest('[data-projections-legend], .kind-legend'))
    .filter(visible)
    .map(describe)
}
