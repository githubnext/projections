import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {diffCardText, parseHttpRoute} from '../dist/index.js'
import {HeldPane, HttpMethod, HttpRoute, SvgHttpMethod} from '../dist/react.js'
import {plain} from './markup.mjs'

const html = element => renderToStaticMarkup(element)

test('a route label splits into its request method and its path', () => {
  assert.deepEqual(parseHttpRoute('GET /api/orders/{id}'), {method: 'GET', path: '/api/orders/{id}'})
  assert.deepEqual(parseHttpRoute('DELETE (/locale/:locale)/articles/:id'), {method: 'DELETE', path: '(/locale/:locale)/articles/:id'})
  // Every method an extractor writes: OpenAPI and Phoenix write TRACE, Phoenix CONNECT.
  assert.deepEqual(parseHttpRoute('TRACE /debug'), {method: 'TRACE', path: '/debug'})
  assert.deepEqual(parseHttpRoute('CONNECT|TRACE /socket'), {method: 'CONNECT|TRACE', path: '/socket'})
  // A route that answers every method, as Rails' `via: :all` and Phoenix's `forward` write it.
  assert.deepEqual(parseHttpRoute('ANY /dev/mailbox'), {method: 'ANY', path: '/dev/mailbox'})
  // A route several methods share, as Rails writes one.
  assert.deepEqual(parseHttpRoute('POST|PUT /webhooks/:provider'), {method: 'POST|PUT', path: '/webhooks/:provider'})
  assert.equal(parseHttpRoute('POST|FETCH /webhooks'), undefined)
  // Not a route: no known method, a lowercase one, or no path after it.
  assert.equal(parseHttpRoute('FETCH /api'), undefined)
  assert.equal(parseHttpRoute('get /api'), undefined)
  assert.equal(parseHttpRoute('GET'), undefined)
  assert.equal(parseHttpRoute('orders.Handler.Get'), undefined)
})

test('a route is its method in a pill, then its path set as code and cut short, the whole route its tooltip', () => {
  const markup = html(createElement(HttpRoute, {method: 'GET', path: '/api/orders/{id}'}))
  assert.equal(
    markup,
    '<span class="pk-http-route" title="GET /api/orders/{id}"><span class="pk-http-verb" data-method="GET"><span class="pk-http-verb-text">GET</span></span><span class="pk-http-path pk-truncate" data-projections-identifier="">/api/orders/{id}</span></span>',
  )
  assert.equal(plain(markup), 'GET/api/orders/{id}')
})

test('a tint colors writes and deletes as categories, and leaves reads neutral', () => {
  const pill = method => html(createElement(HttpMethod, {method, tint: true}))
  for (const method of ['POST', 'PUT', 'PATCH', 'DELETE']) {
    assert.match(pill(method), /^<span class="pk-http-verb" data-method="\w+" data-tint="" data-projections-category="">/u)
  }
  for (const method of ['GET', 'HEAD', 'OPTIONS', 'TRACE', 'CONNECT', 'ANY']) {
    assert.doesNotMatch(pill(method), /data-tint|data-projections-category/u)
  }
  // Untinted, the default, nothing is colored.
  assert.doesNotMatch(html(createElement(HttpMethod, {method: 'DELETE'})), /data-tint/u)
})

test('a changed method is its old pill struck through, an arrow, then its new one, said in words and never tinted', () => {
  const markup = html(createElement(HttpMethod, {method: 'PATCH', was: 'PUT', tint: true}))
  assert.match(markup, /<del class="pk-http-verb" data-method="PUT" data-change="removed">/u)
  assert.match(markup, /<ins class="pk-http-verb" data-method="PATCH" data-change="added">/u)
  assert.match(markup, /class="pk-change-arrow/u)
  assert.doesNotMatch(markup, /data-tint/u)
  assert.match(plain(markup), /^Modified: method PUT to PATCH, PUT.*PATCH$/u)
  // The same method before and after is no change.
  assert.doesNotMatch(html(createElement(HttpMethod, {method: 'GET', was: 'GET'})), /data-change/u)
})

test('a held pane shows its own side of a changed method alone', () => {
  const inPane = pane => html(createElement(HeldPane, {value: pane}, createElement(HttpMethod, {method: 'PATCH', was: 'PUT'})))
  assert.equal(plain(inPane('before')), 'PUT')
  assert.equal(plain(inPane('after')), 'PATCH')
  assert.doesNotMatch(inPane('before'), /data-change/u)
  // A route's tooltip says the method its side shows.
  const route = pane => html(createElement(HeldPane, {value: pane}, createElement(HttpRoute, {method: 'PATCH', was: 'PUT', path: '/a'})))
  assert.match(route('before'), /title="PUT \/a"/u)
  assert.match(route('after'), /title="PATCH \/a"/u)
  assert.match(html(createElement(HttpRoute, {method: 'PATCH', was: 'PUT', path: '/a'})), /title="PATCH \/a"/u)
})

test('a route several methods share draws a pill for each, its text kept whole', () => {
  const markup = html(createElement(HttpMethod, {method: 'POST|PUT', tint: true}))
  assert.match(markup, /^<span class="pk-http-verbs"><span class="pk-http-verb" data-method="POST" data-tint=""/u)
  assert.match(markup, /<span class="sr-only">\|<\/span><span class="pk-http-verb" data-method="PUT" data-tint=""/u)
  assert.equal(plain(markup), 'POST|PUT')
})

test("in SVG a method is a pill and its text, centred on the capitals of the line it leads, marked with its row's change", () => {
  const markup = html(createElement('svg', null, createElement(SvgHttpMethod, {method: 'GET', x: 10, baseline: 30})))
  const number = name => Number(new RegExp(`<rect[^>]* ${name}="([\\d.]+)"`, 'u').exec(markup)?.[1])
  const rect = {x: number('x'), y: number('y'), width: number('width'), height: number('height')}
  const text = /<text x="([\d.]+)" y="([\d.]+)" text-anchor="middle"[^>]*>GET<\/text>/u.exec(markup)
  assert.ok(text, markup)
  assert.equal(rect.x, 10)
  // The method is centred across the pill, on the line's baseline.
  assert.ok(Math.abs(Number(text[1]) - (rect.x + rect.width / 2)) < 0.01, markup)
  assert.equal(Number(text[2]), 30)
  // The pill sits round the capitals: its top above the baseline, its bottom below their middle.
  assert.ok(rect.width > 0 && rect.y < 30 && rect.y + rect.height > 30 - rect.height / 2, markup)
  // It is `HttpMethod`'s box: a line of the extra-small size (12 at 1.5) tall, padded either side, its edges on whole units.
  assert.equal(rect.height, 18)
  assert.ok(Number.isInteger(rect.y) && Number.isInteger(rect.width), markup)
  // At a larger text size it widens with its method, but stays a line tall in card units, as every line pitch does.
  const scaled = html(createElement('svg', null, createElement(SvgHttpMethod, {method: 'GET', x: 10, baseline: 30, textScale: 2})))
  assert.match(scaled, / height="18"/u)
  assert.ok(Number(/ width="([\d.]+)"/u.exec(scaled)?.[1]) > rect.width, scaled)
  assert.match(
    html(createElement('svg', null, createElement(SvgHttpMethod, {method: 'GET', x: 0, baseline: 0, change: 'removed'}))),
    /data-change="removed"/u,
  )
})

test("a renamed route's old and new pills, a diff card's line apart, keep a gap between them", () => {
  const card = diffCardText({
    before: {id: 'route', kind: 'route', label: 'GET /a'},
    after: {id: 'route', kind: 'route', label: 'POST /a'},
    method: side => side.label.split(' ')[0],
  })
  const boxes = card.lines
    .filter(line => line.method)
    .map(line => {
      const svg = html(createElement('svg', null, createElement(SvgHttpMethod, {method: line.method.name, x: 0, baseline: line.y})))
      const [, y, height] = /<rect x="0" y="([\d.]+)" width="[\d.]+" height="([\d.]+)">/u.exec(svg) ?? []
      return {top: Number(y), bottom: Number(y) + Number(height)}
    })
  assert.equal(boxes.length, 2)
  assert.ok(boxes[1].top - boxes[0].bottom >= 2, JSON.stringify(boxes))
})

test('a diff card line its pill leads stands far enough from the lines beside it that the pill clears their text', () => {
  const card = diffCardText({
    after: {id: 'route', kind: 'route', label: 'GET /api/v2/organizations/{organizationId}/projects/{projectId}'},
    method: () => 'GET',
  })
  const labels = card.lines.filter(line => line.className === 'node-label')
  const svg = html(createElement('svg', null, createElement(SvgHttpMethod, {method: 'GET', x: 0, baseline: labels[0].y})))
  const [, y, height] = /<rect x="0" y="([\d.]+)" width="[\d.]+" height="([\d.]+)">/u.exec(svg) ?? []
  const kind = card.lines.find(line => line.y < labels[0].y)
  assert.ok(labels.length > 1 && kind, JSON.stringify(card.lines))
  // A line's text reaches a cap height (about 9 at 12) above its baseline, and a descender (3) under it.
  assert.ok(labels[1].y - 9 - (Number(y) + Number(height)) >= 2, JSON.stringify({labels, y, height}))
  assert.ok(Number(y) - (kind.y + 3) >= 2, JSON.stringify({kind, y}))
  // A renamed route whose old label wraps: the new pill clears the old label's last line too.
  const path = '/api/v2/organizations/{organizationId}/projects/{projectId}'
  const renamed = diffCardText({
    before: {id: 'route', kind: 'route', label: `GET ${path}`},
    after: {id: 'route', kind: 'route', label: `POST ${path}`},
    method: side => side.label.split(' ')[0],
  }).lines.filter(line => line.className === 'node-label')
  const next = renamed.findIndex((line, index) => index > 0 && line.method)
  assert.ok(next > 1, JSON.stringify(renamed))
  const pill = html(createElement('svg', null, createElement(SvgHttpMethod, {method: 'POST', x: 0, baseline: renamed[next].y})))
  const [, top] = /<rect x="0" y="([\d.]+)"/u.exec(pill) ?? []
  assert.ok(Number(top) - (renamed[next - 1].y + 3) >= 2, JSON.stringify({renamed, top}))
})
