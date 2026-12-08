// The value list page's script (value-lists.spec.ts bundles it): an inline `ValueList` of JSON field names in the code
// font, in a card narrow enough that a long camelCase name wraps, its items selectable or not, and changed or not; and,
// if asked, a subtitle in the code font too long for the card.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {ValueList, type ValueItem} from '../src/react/facts.js'
import {CardGrid, ContentView, EntityCard} from '../src/react/layout-components.js'
import {wordBreaks} from '../../testing/src/measure/text-breaks.js'
import '../react.css'

declare global {
  var showValueLists: (emphasis: number, subtitles?: boolean) => void
  var textBreaks: () => ReturnType<typeof wordBreaks>
}

// A camelCase name that wraps, and one word too long for the card, set whole and cut with an ellipsis.
const names = ['closed', 'closedAt', 'closedByPullRequestsReferences', 'comments', 'payloadwithoutanybreakopportunity', 'createdAt']
const items = (prefix: string, changed: boolean, selectable: boolean): ValueItem[] =>
  names.map(name => ({
    key: name,
    label: name,
    ...(changed && (name.startsWith('closedBy') || name.startsWith('payload')) ? {change: 'added' as const} : {}),
    ...(selectable ? {entityId: `${prefix}:${name}`} : {}),
  }))

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
globalThis.showValueLists = (emphasis, subtitles = false) => {
  const card = (id: string, changed: boolean, selectable: boolean) =>
    h(EntityCard, {
      key: id,
      id,
      label: id,
      kind: 'Command',
      // A subtitle in the code font, one long name with separators, wider than the card.
      ...(subtitles ? {subtitle: 'AccountSessionRegistry#authenticate_user_by_token', subtitleFont: 'code' as const} : {}),
      selected: false,
      onSelect: () => undefined,
      emphasis: 0,
      children: h(ValueList, {
        label: 'JSON fields',
        font: 'code',
        items: items(id, changed, selectable),
        emphasis,
        ...(selectable ? {onSelect: () => undefined, selectedId: null} : {}),
      }),
    })
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {width: '260px'}},
        h(ContentView, {
          children: h(CardGrid, {
            label: 'Commands',
            children: [card('plain', false, false), card('selectable', false, true), card('changed', true, true)],
          }),
        }),
      ),
    )
  })
}

globalThis.textBreaks = () => wordBreaks()
