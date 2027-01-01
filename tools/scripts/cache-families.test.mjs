import assert from 'node:assert/strict'
import {test} from 'node:test'
import {family, superseded} from './cache-families.mjs'

const hash = character => character.repeat(64)
const cache = (id, key, created, ref = 'refs/heads/main') => ({id, key, ref, created_at: `2027-01-01T${created}:00Z`})

test('each key main saves is in its family, whatever its hashes', () => {
  assert.equal(family('v0-rust-rust-public-product-Linux-x64-d03d83bf-50d32ef6'), 'v0-rust-rust-public-product-Linux-x64')
  assert.equal(family('v0-rust-windows-build-Windows_NT-x64-7d02508d-67637bed'), 'v0-rust-windows-build-Windows_NT-x64')
  assert.equal(family('v0-rust-build-public-product-Darwin-arm64-b2d5ef26-50d32ef6'), 'v0-rust-build-public-product-Darwin-arm64')
  assert.equal(family(`codeql-overlay-base-database-2-c801913f1ee29663-javascript-2.27.7-${'b'.repeat(40)}-5`), 'codeql-overlay-javascript')
  assert.equal(family(`codeql-dependencies-1-Linux-java-${hash('f')}`), 'codeql-dependencies-1-Linux-java')
  assert.equal(family(`node-cache-Windows-x64-npm-${hash('a')}`), 'node-cache-Windows-x64-npm')
  assert.equal(family(`dotnet-cache-Linux-${hash('0')}`), 'dotnet-cache-Linux')
})

test('a key of any other shape is in no family', () => {
  for (const key of [
    'gradle-home-v2|Linux-X64|public-product[fbe0f4eaf24fd1440c1b228268a8c5f3]',
    'verus-Linux-X64-0.2026.11.02.8bf68ee',
    'dollarlint-schemas-2027-01-01',
    'v0-rust-windows-build-Windows_NT-x64-7d02508d',
    `node-cache-Linux-x64-npm-${'a'.repeat(63)}`,
  ]) {
    assert.equal(family(key), undefined, key)
  }
})

test("every one of a main family but its newest is superseded, and other branches' and pull requests' are not", () => {
  const caches = [
    cache(1, 'v0-rust-windows-test-Windows_NT-x64-7d02508d-67637bed', '02:57'),
    cache(2, 'v0-rust-windows-test-Windows_NT-x64-7d02508d-50d32ef6', '08:02'),
    // A newer environment hash is a newer generation of the same family.
    cache(3, 'v0-rust-windows-test-Windows_NT-x64-11111111-22222222', '09:30'),
    cache(4, 'v0-rust-windows-build-Windows_NT-x64-7d02508d-50d32ef6', '07:50'),
    cache(5, `node-cache-Linux-x64-npm-${hash('a')}`, '03:49'),
    cache(6, `node-cache-Linux-x64-npm-${hash('b')}`, '04:10', 'refs/pull/2171/merge'),
    cache(7, `node-cache-Linux-x64-npm-${hash('c')}`, '05:00', 'refs/heads/release/0.16'),
    cache(8, 'gradle-home-v2|Linux-X64|public-product[aaaa]', '06:35'),
    cache(9, 'gradle-home-v2|Linux-X64|public-product[aaaa]', '07:23'),
  ]
  assert.deepEqual(
    superseded(caches).map(found => found.id),
    [1, 2],
  )
})

test('a family with one cache, or none on main, supersedes nothing', () => {
  assert.deepEqual(superseded([cache(1, `dotnet-cache-Linux-${hash('0')}`, '07:28')]), [])
  assert.deepEqual(superseded([cache(1, `dotnet-cache-Linux-${hash('0')}`, '07:28', 'refs/pull/1/merge')]), [])
  assert.deepEqual(superseded([]), [])
})
