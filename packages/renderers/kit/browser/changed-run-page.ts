// The changed-run page's script (changed-runs.spec.ts bundles it): kit parts that mark a changed value, each holding a
// run of code too long for its line, which breaks where its line ends rather than being cut, so the `wrap-before-cut`
// measure and the word-break measure run on them.
import {createElement as h, type ReactNode} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {textCuts} from '../../testing/src/measure/text-cuts.js'
import {wordBreaks} from '../../testing/src/measure/text-breaks.js'
import {ContentView, EntityCard} from '../src/react/layout-components.js'
import {Fact, Facts} from '../src/react/facts.js'
import {Chip} from '../src/react/chip.js'
import {ValueList} from '../src/react/value-list.js'
import {ProseDiff} from '../src/react/prose-diff.js'
import {PassageDiff} from '../src/react/passage-diff.js'
import {Comparing} from '../src/react/shell/frame.js'
import '../react.css'

/** Each kind of changed value the page draws. */
type ChangedRunKind = 'chip' | 'value-list' | 'prose-diff' | 'passage-rewrite' | 'added-card' | 'added-fact'

declare global {
  var showChangedRun: (kind: ChangedRunKind, width: number) => void
  var cuts: () => ReturnType<typeof textCuts>
  var breaks: () => ReturnType<typeof wordBreaks>
  var cutWords: () => string[]
  var earlyLineEnds: () => string[]
  var showAlternation: (width: number, label: string) => void
}

/** A run of a regular expression with no space or separator, longer than the page's narrow line. */
const run = String.raw`(?:www|mobile)\.`
const runAfter = String.raw`(?:www|mobile|m)\.`

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)

/** What each kind draws: a changed value holding the run. */
const parts: Record<ChangedRunKind, () => ReactNode> = {
  chip: () => h(Chip, {label: run, change: 'added'}),
  'value-list': () =>
    h(ValueList, {
      label: 'patterns',
      display: 'chips',
      code: true,
      items: [{key: 'pattern', label: runAfter, was: run, change: 'modified', paint: false}],
    }),
  // The words a diff keeps apart are drawn apart, so the run both sides share is the long one here.
  'prose-diff': () =>
    h(ProseDiff, {
      before: `Matches \`${String.raw`(?:www|mobile|touch)\.`}\` hosts.`,
      after: `Matches \`${String.raw`(?:www|mobile|touch|m)\.`}\` hosts.`,
    }),
  'passage-rewrite': () =>
    h(PassageDiff, {before: `Old wording matched \`${run}\` only.`, after: `Entirely new phrasing accepts \`${runAfter}\` too.`}),
  'added-card': () =>
    h(EntityCard, {
      id: 'tweet',
      label: 'tweet',
      mark: 'added',
      selected: false,
      onSelect: () => undefined,
      children: h(Facts, {children: h(Fact, {label: 'pattern', font: 'code', children: runAfter})}),
    }),
  // A row that arrives on its own, in a card that is itself unchanged.
  'added-fact': () => h(Facts, {children: h(Fact, {label: 'pattern', font: 'code', change: 'added', children: runAfter})}),
}

globalThis.showChangedRun = (kind, width) => {
  flushSync(() => {
    root.render(h(Comparing, {value: true}, h('div', {className: 'pk', style: {width}}, h(ContentView, {children: parts[kind]()}))))
  })
}
/** An added chip holding `label`, a run with punctuation (a `|`, a `}`) before a piece longer than the rest of its line. */
globalThis.showAlternation = (width, label) => {
  flushSync(() => {
    root.render(
      h(
        Comparing,
        {value: true},
        h('div', {className: 'pk', style: {width}}, h(ContentView, {children: h(Chip, {label, change: 'added'})})),
      ),
    )
  })
}
globalThis.cuts = () => textCuts()
globalThis.breaks = () => wordBreaks()
/** The words set whole and cut short (`pk-unbreakable`), as their text runs past their box. */
globalThis.cutWords = () =>
  [...document.querySelectorAll('.pk-unbreakable-text')].flatMap(word =>
    word.scrollWidth > word.clientWidth + 0.5 ? [word.textContent] : [],
  )
/**
 * The long runs (`pk-anywhere-text`) whose line ends before it must: a line that stops (after a `|`, say) though the
 * character after it would still fit, as each line of a run with no preferred place to break fills to its end.
 */
globalThis.earlyLineEnds = () =>
  [...document.querySelectorAll('.pk-anywhere-text')].flatMap(box => {
    const text = box.firstChild
    if (!(text instanceof Text)) return []
    const room = box.getBoundingClientRect().left + box.clientWidth
    const range = document.createRange()
    // The runs here are ASCII, one code unit a character.
    const rects = Array.from({length: text.data.length}, (_, index) => {
      range.setStart(text, index)
      range.setEnd(text, index + 1)
      return range.getBoundingClientRect()
    })
    return rects.flatMap((rect, index) => {
      const next = rects[index + 1]
      // A line ends here, and the character that starts the next one would have fit after it.
      return next && next.top > rect.top + 1 && rect.right + next.width <= room + 0.5 ? [`${text.data} after ${index + 1}`] : []
    })
  })
