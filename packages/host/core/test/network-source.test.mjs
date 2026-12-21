import assert from 'node:assert/strict'
import test from 'node:test'
import {networkSource, networkSources} from '../dist/index.js'

const fromCi = fetched => ({
  provenance: {execution: {source: 'ci', official: true, ci: {repository: 'owner/repo', run: 4242}, ...(fetched ? {fetched} : {})}},
})
const now = new Date('2026-12-21T12:00:00Z')

test('a side the CLI downloaded from CI says so, and when', () => {
  assert.equal(networkSource(fromCi({at: '2026-12-21T11:59:00Z', now: true}), now), 'CI run 4242 of owner/repo, downloaded just now')
  assert.equal(
    networkSource(fromCi({at: '2026-12-18T09:00:00Z', now: false}), now),
    'CI run 4242 of owner/repo, downloaded 18 Dec, from the cache',
  )
  assert.equal(
    networkSource(fromCi({at: '2025-12-18T09:00:00Z', now: false}), now),
    'CI run 4242 of owner/repo, downloaded 18 Dec 2025, from the cache',
  )
})

test('a side extracted here, or imported from a directory, came from no network', () => {
  assert.equal(networkSource(fromCi(undefined), now), undefined)
  assert.equal(networkSource({provenance: {execution: {source: 'local-workspace'}}}, now), undefined)
  assert.equal(networkSource(undefined, now), undefined)
})

test('each side that came from the network is labelled', () => {
  const sides = [
    {label: 'Base', document: fromCi({at: '2026-12-21T11:59:00Z', now: true})},
    {label: 'Head', document: {provenance: {execution: {source: 'local-in-place'}}}},
  ]
  assert.deepEqual(networkSources(sides, now), ['Base: CI run 4242 of owner/repo, downloaded just now'])
})
