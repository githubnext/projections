import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {resolveHostMessages} from '@githubnext/projections-host'
import {HostMessagesContext} from '@githubnext/projections-host/ui'
import {PairPicker} from '../dist/pickers.js'

test("the pair picker names a revision from its facts in the host's words, as the pane chips do", () => {
  const messages = resolveHostMessages(undefined, {
    locale: 'pl',
    catalogs: {pl: {'revision.working-tree': 'Drzewo robocze', 'revision.separator': ' — '}},
  })
  const choice = {
    key: 'working-tree',
    label: 'Drzewo robocze — niezatwierdzone zmiany',
    revision: {kind: 'working-tree', name: 'working-tree', uncommitted: true},
    document: {},
  }
  const pair = {extractions: [choice], after: choice}
  const markup = renderToStaticMarkup(
    createElement(HostMessagesContext.Provider, {value: messages}, createElement(PairPicker, {pair, layout: 'merged'})),
  )
  assert.match(markup, /aria-hidden="true">Drzewo robocze<\/span>/u)
  assert.doesNotMatch(markup, /Working tree/u)
})
