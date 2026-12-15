import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {parseHttpRoute} from '../dist/index.js'
import {HeldPane, HttpMethod, HttpRoute} from '../dist/react.js'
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
