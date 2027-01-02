// The containment page's script (containment.spec.ts bundles it): every kit part that draws a value, each holding a
// long run of code, a path, a URL, a dotted name or words, at one width, so the spec can sweep widths and find any text
// drawn outside the part that holds it.
import {createElement as h, type ReactNode} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {ContentView, EntityCard} from '../src/react/layout-components.js'
import {Fact, Facts} from '../src/react/facts.js'
import {Field, Fields} from '../src/react/fields.js'
import {Chip} from '../src/react/chip.js'
import {ValueList} from '../src/react/value-list.js'
import {ProseDiff} from '../src/react/prose-diff.js'
import {ValueChange} from '../src/react/diff-components.js'
import {Comparing} from '../src/react/shell/frame.js'
import '../react.css'

/** A value drawn in every part: its key, and its old and new text. */
interface Sample {
  name: string
  key: string
  before: string
  after: string
}

/** What was found outside its part: the part, the text, and by how many pixels. */
interface Escape {
  part: string
  text: string
  over: number
}

declare global {
  var showContainment: (width: number) => void
  var escapes: () => Escape[]
  var stacked: () => Record<string, boolean>
}

const samples: Sample[] = [
  {name: 'regex', key: 'pattern', before: String.raw`(?:www|mobile)\.`, after: String.raw`(?:www|mobile|m)\.`},
  {name: 'anchored', key: 'pattern', before: String.raw`^[A-Z]{3}-[0-9]+$`, after: String.raw`^[A-Z]{3}-[0-9]{1,9}$`},
  {
    name: 'url',
    key: 'endpoint',
    before: 'https://api.example.com/v2/organizations/{org}/members',
    after: 'https://api.example.com/v3/organizations/{org}/members?role=admin',
  },
  {
    name: 'path',
    key: 'source',
    before: 'packages/renderers/kit/src/react/value-text.tsx',
    after: 'packages/renderers/kit/src/react/value-change-parts.tsx',
  },
  {
    name: 'dotted',
    key: 'class',
    before: 'com.githubnext.projections.extractors.spring.GoldenTest',
    after: 'com.githubnext.projections.extractors.springboot.GoldenTest',
  },
  {name: 'words', key: 'description', before: 'Retries failed deliveries', after: 'Retries failed deliveries with exponential backoff'},
]

/** Each part a sample is drawn in, by name. */
const parts: Record<string, (sample: Sample) => ReactNode> = {
  'added card': sample =>
    h(EntityCard, {
      id: `${sample.name}-added`,
      label: 'tweet',
      mark: 'added',
      selected: false,
      onSelect: () => undefined,
      children: h(Facts, {
        children: [
          h(Fact, {key: 'value', label: sample.key, font: 'code', children: sample.after}),
          h(Fact, {key: 'method', label: 'method', children: 'GET'}),
        ],
      }),
    }),
  'modified fact': sample =>
    h(EntityCard, {
      id: `${sample.name}-modified`,
      label: 'tweet',
      mark: 'modified',
      selected: false,
      onSelect: () => undefined,
      children: h(Facts, {
        children: h(Fact, {label: sample.key, children: h(ValueChange, {font: 'code', before: sample.before, after: sample.after})}),
      }),
    }),
  fields: sample =>
    h(EntityCard, {
      id: `${sample.name}-fields`,
      label: 'tweet',
      selected: false,
      onSelect: () => undefined,
      children: h(Fields, {
        children: [h(Field, {key: 'value', name: sample.key, children: sample.after}), h(Field, {key: 'id', name: 'id', children: '42'})],
      }),
    }),
  'added chip': sample => h(Chip, {label: sample.after, change: 'added'}),
  'unchanged chip': sample => h(Chip, {label: sample.after}),
  'value list': sample =>
    h(ValueList, {
      label: 'values',
      display: 'chips',
      code: true,
      items: [{key: sample.key, label: sample.after, was: sample.before, change: 'modified', paint: false}],
    }),
  'inline list': sample =>
    h(ValueList, {
      label: 'values',
      code: true,
      items: [
        {key: 'kept', label: 'www'},
        {key: sample.key, label: sample.after, was: sample.before, change: 'modified'},
        {key: 'added', label: 'mobile', change: 'added'},
      ],
    }),
  'prose diff': sample => h(ProseDiff, {before: `Matches \`${sample.before}\` here.`, after: `Matches \`${sample.after}\` here.`}),
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)

globalThis.showContainment = width => {
  flushSync(() => {
    root.render(
      h(
        Comparing,
        {value: true},
        h(
          'div',
          {className: 'pk', style: {display: 'flex', flexDirection: 'column', gap: 16, padding: 16}},
          samples.flatMap(sample =>
            Object.entries(parts).map(([part, draw]) =>
              h(
                'div',
                {key: `${sample.name}:${part}`, 'data-part': `${sample.name} · ${part}`, style: {width}},
                h(ContentView, {children: draw(sample)}),
              ),
            ),
          ),
        ),
      ),
    )
  })
}

/** How far a rectangle runs past `bound` on either side, in pixels. */
const past = (rect: DOMRect, bound: DOMRect) => Math.max(bound.left - rect.left, rect.right - bound.right, 0)

/** What of `rect` shows through every box between `node` and `stop` that clips its overflow. */
function shown(rect: DOMRect, node: Element, stop: Element): DOMRect | undefined {
  let left = rect.left
  let right = rect.right
  for (let element: Element | null = node; element && element !== stop; element = element.parentElement) {
    if (getComputedStyle(element).overflowX === 'visible') continue
    const clip = element.getBoundingClientRect()
    left = Math.max(left, clip.left)
    right = Math.min(right, clip.right)
  }
  return right - left > 0.5 ? new DOMRect(left, rect.top, right - left, rect.height) : undefined
}

/**
 * Every line of text that shows past the part holding it (its card or chip, else the part's width), what a box clips
 * counting only for what shows, and any card or chip wider than its part.
 */
globalThis.escapes = () =>
  [...document.querySelectorAll<HTMLElement>('[data-part]')].flatMap(part => {
    const name = part.dataset.part ?? ''
    const own = part.getBoundingClientRect()
    const shell = part.querySelector('.pk-entity-card, .pk-chip')
    const bound = (shell ?? part).getBoundingClientRect()
    const found: Escape[] = []
    if (shell && past(bound, own) > 0.5) found.push({part: name, text: '(its card or chip)', over: Math.round(past(bound, own))})
    const walker = document.createTreeWalker(part, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const parent = node.parentElement
      if (!parent || !node.textContent?.trim() || parent.closest('.sr-only, [aria-hidden="true"]')) continue
      const range = document.createRange()
      range.selectNodeContents(node)
      for (const rect of range.getClientRects()) {
        const visible = shown(rect, parent, part)
        if (visible && past(visible, bound) > 0.5) found.push({part: name, text: node.textContent, over: Math.round(past(visible, bound))})
      }
    }
    return found
  })

/** Whether each part's key-value list stacks its values under its keys. */
globalThis.stacked = () =>
  Object.fromEntries(
    [...document.querySelectorAll<HTMLElement>('[data-part]')].flatMap(part => {
      const list = part.querySelector('.pk-facts')
      return list ? [[part.dataset.part ?? '', list.hasAttribute('data-stacked')]] : []
    }),
  )
