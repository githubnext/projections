// The scope cover page's script (scope-cover.spec.ts bundles it): a list that glides across a switch between Changes
// and All (`useScopeGlide`), in which the rows both scopes draw slide past rows only All draws, which arrive where they
// pass or leave from there; and a row above them that a kit layout fit (`layoutFit`) makes taller in All once each
// commit is drawn, as a long token or a wrapping replacement does, before paint, all in a card that clips them and
// striped, so rows arriving above a row move it onto the other stripe; and below them two notes whose words
// All wraps onto more lines, as a narrower column does, and whose first word a layout fit marks in All; and, once
// asked (`render`'s `far`), more such notes far below the view; and a note whose value is a run of text that wraps.
import {createElement as h, useRef} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
import type {HostMessage} from '@githubnext/projections-renderer-sdk/protocol'
import {useScopeGlide} from '../src/react/shell/scope-glide.js'
import {layoutFit} from '../src/react/layout-fit.js'
import {inkBoxes} from '../src/react/glide-ink.js'
import {glideMovers} from '../src/react/glide-covers.js'
import {ownViewChangeAttribute} from '@githubnext/projections-renderer-sdk/presentation'

declare global {
  var scopeCover: {
    render: (scoped: boolean, far?: number, bare?: boolean | 'own') => void
    send: (message: HostMessage) => void
    /** Where an element draws its marks, as the glide's covers measure it (`inkBoxes`). */
    ink: (element: Element) => {x: number; y: number; width: number; height: number} | undefined
    /** The parts it draws, leaving out `apart` and what it holds, which go their own way. */
    parts: (element: Element, apart?: Element) => {x: number; y: number; width: number; height: number}[]
    /**
     * How wide each part of what `held` draws covers, as the glide's movers do, in `holder`, held still or, `from` CSS px
     * further down, gliding to where it is while `holder` stays.
     */
    moverWidths: (holder: Element, held: Element, from?: number) => number[]
  }
}

const listeners = new Set<(message: HostMessage) => void>()
const ignore = () => undefined
/** A client that tells the glide only what the test sends, and reports nothing. */
const client: RendererClient = {
  channel: 'scope-cover',
  subscribe(listener) {
    listeners.add(listener)
    return () => {
      listeners.delete(listener)
    }
  },
  rendered: ignore,
  select: ignore,
  annotation: ignore,
  legend: ignore,
  summary: ignore,
  scope: ignore,
  drawn: ignore,
  details: ignore,
  height: ignore,
  aspect: ignore,
  width: ignore,
  steps: ignore,
  open: ignore,
  error: ignore,
  hover: ignore,
  anchor: ignore,
  viewport: ignore,
  declareOptions: ignore,
  setControl: ignore,
  requestDocument: () => Promise.resolve(''),
  observeHeight: () => ignore,
  dispose: ignore,
}

/** Marks each fitted row tall that asks to be, after the commit that draws it, as the kit's layout fits mark theirs. */
const useTallFit = layoutFit(rows => {
  for (const row of rows) row.toggleAttribute('data-tall', row.dataset.wants === 'tall')
})

/** A row both scopes draw, taller in All once its fit has run. */
function Fitted({scoped}: {scoped: boolean}) {
  const ref = useTallFit(true)
  // The fit's ref is typed for a span: the row is one, drawn as a list item.
  return h(
    'span',
    {ref, role: 'listitem', className: 'row fitted', 'data-entity-id': 'fitted', 'data-wants': scoped ? 'short' : 'tall'},
    'Fitted',
  )
}

/** Marks each fitted word that asks to be, after the commit that draws it, as a layout fit marks a long token. */
const useMarkFit = layoutFit(spans => {
  for (const span of spans) span.toggleAttribute('data-marked', span.dataset.wants === 'marked')
})

/** A note's first word, which a layout fit marks in All once each commit is drawn. */
function MarkedWord({scoped, word}: {scoped: boolean; word: string}) {
  const ref = useMarkFit(true)
  return h('span', {ref, className: 'word', 'data-wants': scoped ? 'plain' : 'marked'}, word)
}

/** The words of a note that both scopes draw, as tokens of their own. */
const words = ['alpha', 'beta', 'gamma', 'delta', 'epsilon', 'zeta']

/** The rows only All draws, between the fitted row and the two that slide past them. */
const arriving = ['new-1', 'new-2', 'new-3']

/** How far below the view, CSS px, the notes asked for past the first are drawn. */
const farBelow = 4000

/** A note whose words All wraps onto more lines, as a narrower column does. */
function Note({scoped}: {scoped: boolean}) {
  return h(
    'p',
    {className: 'note', style: {width: scoped ? 360 : 180}},
    ...words.flatMap((word, index) => [
      index ? ' ' : '',
      index ? h('span', {key: word, className: 'word'}, word) : h(MarkedWord, {key: word, scoped, word}),
    ]),
  )
}

/** A note whose value is a run of text (no box of its own) that starts partway along its first line and wraps. */
function RunNote({scoped}: {scoped: boolean}) {
  return h(
    'p',
    {className: 'note', style: {width: scoped ? 360 : 180}},
    h('span', null, 'lead '),
    h('span', null, 'gamma delta epsilon zeta eta theta iota kappa'),
  )
}

/** A note whose words All wraps onto more lines, and of which Changes drops the last. */
function LosingNote({scoped}: {scoped: boolean}) {
  const kept = ['one', 'two', 'three', 'four', 'five']
  return h(
    'p',
    {className: 'note', style: {width: scoped ? 360 : 140}},
    ...[...kept, ...(scoped ? [] : ['six'])].flatMap((word, index) => [index ? ' ' : '', h('span', {key: word, className: 'word'}, word)]),
  )
}

function View({scoped, far, bare}: {scoped: boolean; far: number; bare: boolean | 'own'}) {
  const page = useRef<HTMLDivElement>(null)
  useScopeGlide(page, client, scoped ? {} : undefined, {reducedMotion: false}, true)
  // Only a row the new scope paints another color: nothing moves, arrives or leaves.
  if (bare !== false) {
    return h(
      'div',
      {ref: page, className: 'page'},
      h(
        'div',
        {
          className: 'row',
          'data-entity-id': 'solo',
          // Asked to, a row that moves itself: its change, its color included, is its own.
          ...(bare === 'own' ? {[ownViewChangeAttribute]: ''} : {}),
          style: {background: scoped ? 'rgb(10, 20, 30)' : 'rgb(200, 200, 200)'},
        },
        'Solo',
      ),
    )
  }
  const row = (id: string) => h('li', {key: id, className: 'row', 'data-entity-id': id}, `Row ${id}`)
  return h(
    'div',
    {ref: page, className: 'page'},
    // In a card that clips what it holds, as the kit's groups do: shorter in Changes, which draws fewer rows.
    h(
      'section',
      {className: 'pk-group card'},
      h(
        'ul',
        {className: 'list'},
        row('first'),
        h(Fitted, {key: 'fitted', scoped}),
        ...(scoped ? [] : arriving.map(row)),
        row('second'),
        row('third'),
        // Last in the card, and taller in All, so it reaches past where the card was as the switch starts.
        h('li', {key: 'grower', className: 'row grower', 'data-entity-id': 'grower', 'data-tall': scoped ? undefined : ''}, 'Row grower'),
        // Only in All, after it: the card grows to hold it.
        ...(scoped ? [] : [row('tail')]),
      ),
    ),
    // A second card just after the first, whose start margin collapses with the first's end margin.
    h('section', {key: 'next', className: 'pk-group next'}, h('span', {className: 'row', 'data-entity-id': 'next'}, 'Row next')),
    // Below the list, so it moves as the list grows: narrower in All, so its words wrap onto more lines there; a second
    // just under it, which slides down as the first grows while its own words rewrap too.
    h(Note, {key: 'note', scoped}),
    // A card that keeps its footer at its foot (as the kit's entity cards do), shorter in Changes.
    h(
      'section',
      {key: 'footed', className: 'pk-frame footed'},
      ...(scoped ? [] : [h('span', {key: 'extra', className: 'row', 'data-entity-id': 'extra'}, 'Row extra')]),
      h('span', {key: 'foot', className: 'row foot', 'data-entity-id': 'foot'}, 'Foot'),
    ),
    // A card whose footer a box laid over it keeps at its foot, so the footer, not that box, moves with its height.
    h(
      'section',
      {key: 'pinned', className: 'pk-frame pinned'},
      h('span', {key: 'pinned-row', className: 'row', 'data-entity-id': 'pinned-row'}, 'Row pinned'),
      ...(scoped ? [] : [h('span', {key: 'pinned-extra', className: 'row', 'data-entity-id': 'pinned-extra'}, 'Row pinned extra')]),
      h('div', {key: 'pin-box', className: 'pin-box'}, h('span', {className: 'row pin', 'data-entity-id': 'pin'}, 'Pin')),
    ),
    h(Note, {key: 'stacked', scoped}),
    h(LosingNote, {key: 'losing', scoped}),
    // Only text in Changes; in All, a word of its own as well, and wrapped onto more lines.
    h(
      'p',
      {key: 'gaining', className: 'note', style: {width: scoped ? 360 : 140}},
      'seven eight nine ten',
      ...(scoped ? [] : [' ', h('span', {key: 'twelve'}, 'twelve')]),
    ),
    // Only in All: a note whose value is a run of text that wraps, drawn leaving.
    ...(scoped
      ? []
      : [
          h(
            'p',
            {key: 'leaving-run', className: 'note', style: {width: 180}},
            h('span', null, 'first '),
            h('span', null, 'omega sigma lambda kappa iota theta'),
          ),
        ]),
    h(RunNote, {key: 'run', scoped}),
    ...(far ? [h('div', {key: 'gap', style: {height: farBelow}})] : []),
    ...Array.from({length: far}, (_, index) => h(Note, {key: `far-${index}`, scoped})),
  )
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
flushSync(() => root.render(h(View, {scoped: false, far: 0, bare: false})))
globalThis.scopeCover = {
  render: (scoped, far = 0, bare: boolean | 'own' = false) => flushSync(() => root.render(h(View, {scoped, far, bare}))),
  send(message) {
    for (const listener of listeners) listener(message)
  },
  ink: element => inkBoxes(() => false).ink(element),
  parts: (element, apart) =>
    inkBoxes(
      () => false,
      each => each === apart,
    ).parts(element),
  moverWidths(holder, held, from = 0) {
    const box = (element: Element) => {
      const {x, y, width, height} = element.getBoundingClientRect()
      return {x, y, width, height}
    }
    const items = [
      {key: holder, was: box(holder), now: box(holder)},
      {key: held, parent: holder, was: {...box(held), y: box(held).y + from}, now: box(held)},
    ]
    return glideMovers(items)
      .filter(mover => mover.key === held)
      .map(mover => mover.path.box.width)
  },
}
