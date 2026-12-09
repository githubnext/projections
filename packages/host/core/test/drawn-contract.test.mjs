import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {DefaultStatus} from '../dist/stage/status.js'
import {loadingPane} from '../dist/pane.js'

const status = pane => renderToStaticMarkup(createElement(DefaultStatus, {pane, title: 'Custom', reducedMotion: true}))

test('a pane whose renderer painted without saying what it draws says it breaks the contract, beside the picture', () => {
  const ready = {...loadingPane, status: 'ready'}
  assert.equal(status(ready), '')
  const breach = status({...ready, undrawn: true})
  assert.match(breach, /role="note"/u)
  assert.match(breach, /The Custom renderer breaks the renderer contract: It painted without saying what it draws/u)
  // A renderer's own error is said first.
  assert.match(status({...ready, undrawn: true, rendererErrors: ['boom']}), /reported a problem: boom/u)
})
