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
  // It says the likely cause, a bundle built with an SDK before renderers said what they draw, and what to do.
  assert.match(
    breach,
    /Most likely its bundle was built with a renderer SDK before 0\.4\.0, which didn&#x27;t send it: rebuild the bundle against the current SDK/u,
  )
  // A renderer's own error is said first.
  assert.match(status({...ready, undrawn: true, rendererErrors: ['boom']}), /reported a problem: boom/u)
})
