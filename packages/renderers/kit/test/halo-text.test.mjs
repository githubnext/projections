import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {HaloText} from '../dist/react.js'

const texts = markup => [...markup.matchAll(/<text\b[^>]*>/gu)].map(match => match[0])

test("HaloText's halo is only drawn: focus, role, names and handlers stay on the letters", () => {
  const markup = renderToStaticMarkup(
    createElement(HaloText, {id: 'name', tabIndex: 0, role: 'button', 'aria-label': 'docs', onClick: () => undefined, x: 4}, 'docs'),
  )
  const [halo, ink] = texts(markup)
  assert.match(halo, /aria-hidden="true"/u)
  assert.doesNotMatch(halo, /tabindex|role=|aria-label|id=/u)
  assert.match(halo, /x="4"/u)
  assert.match(ink, /tabindex="0"/u)
  assert.match(ink, /role="button"/u)
  assert.match(ink, /aria-label="docs"/u)
  assert.match(ink, /id="name"/u)
})

test('HaloText fades its two passes as one, whether opacity is a prop or a style', () => {
  for (const props of [{opacity: 0.5}, {style: {opacity: 0.5, fontWeight: 600}}]) {
    const markup = renderToStaticMarkup(createElement(HaloText, props, 'docs'))
    assert.match(markup, /^<g [^>]*opacity[:=]"?0\.5/u, markup)
    for (const text of texts(markup)) assert.doesNotMatch(text, /opacity/u, markup)
  }
  assert.match(texts(renderToStaticMarkup(createElement(HaloText, {style: {fontWeight: 600}}, 'docs')))[0], /font-weight:600/u)
})
