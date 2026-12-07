import assert from 'node:assert/strict'
import test from 'node:test'
import {interleave, listedTests, parseShard, testList, testListLine, type ListedTest} from '../src/lib/ci-shard.ts'

const tests = (file: string, count: number, project = 'webkit-desktop'): ListedTest[] =>
  Array.from({length: count}, (_, index) => ({project, file, titles: [`test ${index}`], spec: file}))

test('listedTests reads a JSON report in order, with describe titles and without anonymous ones', () => {
  const report = {
    suites: [
      {
        title: 'graph/browser/a.spec.ts',
        file: 'graph/browser/a.spec.ts',
        specs: [{title: 'first', file: 'graph/browser/a.spec.ts', tests: [{projectName: 'webkit-desktop'}]}],
        suites: [
          {
            title: 'outer',
            suites: [{title: '', specs: [{title: 'inner', file: 'kit/browser/status.ts', tests: [{projectName: 'webkit-desktop'}]}]}],
          },
        ],
      },
    ],
  }
  assert.deepEqual(listedTests(report), [
    {project: 'webkit-desktop', file: 'graph/browser/a.spec.ts', titles: ['first'], spec: 'graph/browser/a.spec.ts'},
    {project: 'webkit-desktop', file: 'kit/browser/status.ts', titles: ['outer', 'inner'], spec: 'graph/browser/a.spec.ts'},
  ])
})

test('interleave gives every test to exactly one shard, and each file splits evenly between them', () => {
  const all = [...tests('a.spec.ts', 10), ...tests('b.spec.ts', 3), ...tests('c.spec.ts', 7)]
  const shards = [1, 2, 3].map(current => interleave(all, {current, total: 3}))
  assert.deepEqual(shards.flat().map(testListLine).toSorted(), all.map(testListLine).toSorted())
  for (const file of ['a.spec.ts', 'b.spec.ts', 'c.spec.ts']) {
    const counts = shards.map(shard => shard.filter(listed => listed.file === file).length)
    assert.ok(Math.max(...counts) - Math.min(...counts) <= 1, `${file}: ${counts.join(', ')}`)
  }
  const sizes = shards.map(shard => shard.length)
  assert.ok(Math.max(...sizes) - Math.min(...sizes) <= 1, sizes.join(', '))
})

test('interleave spreads a file whose every third test runs, which dealing in file order would give one shard', () => {
  const all = tests('checks.spec.ts', 300)
  const running = (shard: ListedTest[]) => shard.filter(listed => Number(listed.titles[0]?.split(' ')[1]) % 3 === 1).length
  const counts = [1, 2, 3].map(current => running(interleave(all, {current, total: 3})))
  for (const count of counts) assert.ok(count > 20 && count < 50, counts.join(', '))
})

test('testList loads the spec of a test it imports, unless the list already names the spec', () => {
  const imported: ListedTest = {project: 'p', file: 'kit/browser/status.ts', titles: ['graph/x: status'], spec: 'graph/browser/a.spec.ts'}
  const own: ListedTest = {project: 'p', file: 'graph/browser/a.spec.ts', titles: ['own'], spec: 'graph/browser/a.spec.ts'}
  const [line, loader, ...rest] = testList([imported])
  assert.equal(line, '[p] › kit/browser/status.ts › graph/x: status')
  assert.match(loader ?? '', /^\[p\] › graph\/browser\/a\.spec\.ts › /u)
  assert.deepEqual(rest, [])
  assert.equal(testList([imported, own]).length, 2)
})

test('testListLine names a test as --test-list reads it, and refuses titles it would misread', () => {
  assert.equal(
    testListLine({project: 'p', file: 'a/b.spec.ts', titles: ['d', 't > u'], spec: 'a/b.spec.ts'}),
    '[p] › a/b.spec.ts › d › t > u',
  )
  for (const title of ['a › b', ' padded', '']) {
    assert.throws(() => testListLine({project: 'p', file: 'a.spec.ts', titles: [title], spec: 'a.spec.ts'}), /can't name/u)
  }
})

test('parseShard reads current/total', () => {
  assert.deepEqual(parseShard('2/3'), {current: 2, total: 3})
  for (const shard of ['0/3', '4/3', '3', 'a/b']) assert.throws(() => parseShard(shard), /current\/total/u)
})
