// The step sign page's script (step-signs.spec.ts bundles it): an inline `ValueList` of JSON field names in the code
// font, in a card narrow enough that long names wrap, whose changed items' signs grow on the progress clock
// (`ValueItem.sign`) to the growth asked for, at the host highlighting asked for: one added, one removed, one modified
// with a previous value, among unchanged ones; selectable or not; or, plain, every item unchanged.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {ValueList, type ValueItem} from '../src/react/facts.js'
import {CardGrid, ContentView, EntityCard} from '../src/react/layout-components.js'
import '../react.css'

declare global {
  var showSigns: (growth: number, highlighting: number, selectable?: boolean, plain?: boolean) => void
}

const fields: [string, ValueItem['change']][] = [
  ['closed', 'unchanged'],
  ['closedByPullRequestsReferences', 'added'],
  ['comments', 'unchanged'],
  ['createdAt', 'removed'],
  ['issueType', 'modified'],
  ['subIssuesSummary', 'unchanged'],
  ['updatedAt', 'added'],
]

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
globalThis.showSigns = (growth, highlighting, selectable = false, plain = false) => {
  // A change's emphasis follows the host's highlighting and its step; its sign, the step alone.
  // Plain, every item is unchanged: the list as an unchanged comparison draws it.
  const items: ValueItem[] = fields.map(([name, change]) => ({
    key: name,
    label: name,
    change: plain ? 'unchanged' : change,
    ...(change === 'unchanged' || plain ? {} : {sign: growth}),
    // A modified item with a previous value: stepping, it shows only its value.
    ...(change === 'modified' ? {was: 'issueKind'} : {}),
    ...(selectable ? {entityId: `field:${name}`} : {}),
  }))
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {width: '300px'}},
        h(ContentView, {
          children: h(CardGrid, {
            label: 'Commands',
            children: h(EntityCard, {
              id: 'list',
              label: 'issue list',
              kind: 'Command',
              selected: false,
              onSelect: () => undefined,
              emphasis: 0,
              children: h(ValueList, {
                label: 'JSON fields',
                font: 'code',
                items,
                emphasis: growth * highlighting,
                ...(selectable ? {onSelect: () => undefined, selectedId: null} : {}),
              }),
            }),
          }),
        }),
      ),
    )
  })
}
