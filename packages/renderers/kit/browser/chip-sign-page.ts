// The chip sign page's script (chip-signs.spec.ts bundles it): a Hugo-like comparison of template functions drawn
// with the kit's `Chip` and `Chips` on the kit's own timeline, as a renderer draws them, at any progress. `rows` is a
// namespace whose functions are rows, a chip and its signature each; `lines` is every namespace as a card of chips
// that wrap.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import type {Comparison, Entity, Extraction} from '@githubnext/projections-schemas'
import {scheduleSteps} from '@githubnext/projections-renderer-sdk/presentation'
import {classifyChange, stepEmphasis, stepSigns} from '../src/emphasis.js'
import {comparisonModel} from '../src/model.js'
import {createStagedTimeline} from '../src/stages.js'
import {Chip} from '../src/react/chip.js'
import {Chips} from '../src/react/chips.js'
import {Group} from '../src/react/layout-components.js'
import '../react.css'

export interface ChipScene {
  scene: 'rows' | 'lines'
  before: Extraction
  after: Extraction
  comparison: Comparison
  progress: number
  /** The host's change highlighting now (`ProgressPayload.highlighting`): its endpoint fade included, 0 when off. */
  highlighting: number
  /** One static diff, every change's sign whole. */
  diff?: boolean
}

/** One chip list (or, `alone`, a row of chips outside one), each chip growing its sign as far as `grow` says. */
export interface ChipList {
  /** The width of the box holding the chips, in pixels, or `max-content` to size it to them. */
  width: number | 'max-content'
  alone?: boolean
  chips: {name: string; change: 'added' | 'unchanged'; grow: number; status?: boolean}[]
}

declare global {
  /** Draws a scene, given as JSON (`ChipScene`). */
  var showChips: (scene: string) => void
  /** Draws a chip list, given as JSON (`ChipList`). */
  var showList: (list: string) => void
}

const root = createRoot(document.getElementById('root') ?? document.body)
const text = (entity: Entity | undefined, key: string) => {
  const value = entity?.data?.[key]
  return typeof value === 'string' ? value : ''
}

globalThis.showChips = json => {
  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- The spec sends a ChipScene, as JSON.
  const {scene, before, after, comparison, progress: at, highlighting, diff = false} = JSON.parse(json) as ChipScene
  const progress = diff ? 1 : at
  const model = comparisonModel(before, after, comparison)
  const schedule = scheduleSteps(model, 1)
  const emphasis = stepEmphasis(diff ? [] : schedule, progress, highlighting)
  const sign = stepSigns(schedule, progress, diff ? 'diff' : undefined)
  const timeline = createStagedTimeline(model, schedule)
  const functions = model.entities.filter(row => (row.after ?? row.before)?.kind === 'function')
  const chip = (row: (typeof functions)[number]) => {
    const change = classifyChange(row)
    const entity = progress < 0.5 ? (row.before ?? row.after) : (row.after ?? row.before)
    return h(Chip, {
      key: row.id,
      label: entity?.label ?? row.id,
      change,
      emphasis: emphasis(row),
      sign: sign(row),
      id: row.id,
      unit: true,
      onSelect: () => undefined,
      selected: false,
    })
  }
  // In the diff every function of either revision is drawn; on the timeline each fades in or out with its step.
  const opacity = (row: (typeof functions)[number]) => (diff ? 1 : timeline.rowPresence(row.id, progress).opacity)
  const namespaces = [...new Set(functions.map(row => text(row.after ?? row.before, 'namespace')))]
  const [first = ''] = namespaces
  const of = (namespace: string) => functions.filter(row => text(row.after ?? row.before, 'namespace') === namespace)
  const rows = () =>
    h(Group, {
      title: first,
      titleFont: 'code',
      meta: 'template functions',
      padded: true,
      children: of(first).map(row =>
        h(
          'div',
          {key: row.id, className: 'chip-row', 'data-row': row.id, style: {opacity: opacity(row)}},
          chip(row),
          h('span', {className: 'chip-signature'}, text(row.after ?? row.before, 'signature')),
        ),
      ),
    })
  // Each chip fades with its function's presence, in a box of its own, as a renderer fades an item.
  const cards = () =>
    h(
      'div',
      {className: 'chip-cards'},
      namespaces.map(namespace =>
        h(Group, {
          key: namespace,
          title: namespace,
          titleFont: 'code',
          meta: 'template functions',
          padded: true,
          children: h(Chips, {
            label: `${namespace} functions`,
            children: of(namespace).map(row => h('span', {key: row.id, className: 'chip-fade', style: {opacity: opacity(row)}}, chip(row))),
          }),
        }),
      ),
    )
  flushSync(() => root.render(h('div', {className: 'pk pk-stage chip-stage', 'data-scene': scene}, scene === 'rows' ? rows() : cards())))
}

globalThis.showList = json => {
  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- The spec sends a ChipList, as JSON.
  const {width, alone = false, chips} = JSON.parse(json) as ChipList
  const drawn = chips.map(chip =>
    h(Chip, {
      key: chip.name,
      label: chip.name,
      change: chip.change,
      sign: chip.grow,
      id: chip.name,
      unit: true,
      onSelect: () => undefined,
      ...(chip.status ? {status: {status: chip.change}} : {}),
    }),
  )
  flushSync(() =>
    root.render(
      h(
        'div',
        {className: 'pk pk-stage chip-stage'},
        h(
          'div',
          {className: 'chip-list', style: {width, display: width === 'max-content' ? 'inline-block' : 'block'}},
          alone ? h('div', {className: 'chip-row'}, drawn) : h(Chips, {label: 'Functions', children: drawn}),
        ),
      ),
    ),
  )
}
