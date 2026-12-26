// The status spacing page's script (status-spacing.spec.ts bundles it): a change's status as a renderer sets it beside
// a label, its icon alone (`ChangeGlyph`, at the label's size) and its icon and words (`ChangeStatus`, which sets itself
// at xs), at the font size asked for; with `inherit`, `ChangeStatus` takes that size too, so its icon-and-words part is
// measured at every size. And groups whose meta holds a change's icon, so the meta line's offset is measured too.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {ChangeGlyph, ChangeStatus} from '../src/react/components.js'
import {ContentView, EntityCard, Group} from '../src/react/layout-components.js'
import {Comparing} from '../src/react/shell/frame.js'
import '../react.css'

declare global {
  var showStatuses: (fontSize: string, inherit?: boolean) => void
  var showCardStatus: () => void
  var showLineStatus: () => void
  var showGroupMeta: () => void
}

const changes = ['added', 'removed', 'modified'] as const

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
globalThis.showStatuses = (fontSize, inherit = false) => {
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {width: '480px'}},
        inherit ? h('style', null, '.pk .pk-change-status { font-size: inherit; }') : null,
        h(ContentView, {
          children: changes.map(change =>
            h(
              'div',
              {key: change, style: {fontSize: `var(--projections-${fontSize === 'md' ? 'font-size' : `font-size-${fontSize}`})`}},
              h(ChangeGlyph, {change: {status: change}, emphasis: 1}),
              ' Arrange submenu ',
              h(ChangeStatus, {change: {status: change}, emphasis: 1}),
            ),
          ),
        }),
      ),
    )
  })
}

// A narrow card renamed and changed, its status in its name row (`statusPlacement="name"`): more words than its cell holds.
globalThis.showCardStatus = () => {
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {width: '220px'}},
        h(Comparing, {
          value: true,
          children: h(
            'ul',
            {className: 'pk-card-grid'},
            h(EntityCard, {
              id: 'card',
              label: 'engine/verified',
              titleFont: 'code',
              selected: false,
              onSelect: () => undefined,
              change: {status: 'modified', renamed: true},
              statusPlacement: 'name',
              emphasis: 1,
            }),
          ),
        }),
      ),
    )
  })
}

// A status kept to one line on its own (`ChangeStatus` `line`), renamed and changed, in a cell narrower than its words.
globalThis.showLineStatus = () => {
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison'},
        h(ChangeStatus, {change: {status: 'modified', renamed: true}, emphasis: 1, line: true}),
      ),
    )
  })
}

/**
 * Groups whose meta holds a hard edge (a change's icon, `ChangeGlyph`), so the spacing check holds the meta line's
 * offset to the scale: with the subject's icon, which the meta starts past, and without it; and meta that wraps.
 */
globalThis.showGroupMeta = () => {
  // Words first, so each line of the meta starts with text, as the title does.
  const meta = ['3 routes ', h(ChangeGlyph, {key: 'glyph', change: {status: 'modified'}, emphasis: 1}), ' changed']
  const long = ['12 routes added '.repeat(6), h(ChangeGlyph, {key: 'glyph', change: {status: 'added'}, emphasis: 1})]
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {width: '360px'}},
        h(ContentView, {
          children: [
            h(Group, {key: 'icon', title: 'Router', icon: 'workload', meta, children: 'GET /orders/{id}'}),
            h(Group, {key: 'wraps', title: 'Endpoint', icon: 'workload', meta: long, children: 'GET /orders/{id}'}),
            h(Group, {key: 'plain', title: 'Generators', meta, children: 'GET /orders/{id}'}),
          ],
        }),
      ),
    )
  })
}
