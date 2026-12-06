import assert from 'node:assert/strict'
import test from 'node:test'
import {interleave, listedTests, parseShard, testListLine, type ListedTest} from '../src/lib/ci-shard.ts'

const tests = (file: string, count: number, project = 'webkit-desktop'): ListedTest[] =>
  Array.from({length: count}, (_, index) => ({project, file, titles: [`test ${index}`]}))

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
            suites: [{title: '', specs: [{title: 'inner', file: 'graph/browser/a.spec.ts', tests: [{projectName: 'webkit-desktop'}]}]}],
          },
        ],
      },
    ],
  }
  assert.deepEqual(listedTests(report), [
    {project: 'webkit-desktop', file: 'graph/browser/a.spec.ts', titles: ['first']},
    {project: 'webkit-desktop', file: 'graph/browser/a.spec.ts', titles: ['outer', 'inner']},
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

test('testListLine names a test as --test-list reads it, and refuses titles it would misread', () => {
  assert.equal(testListLine({project: 'p', file: 'a/b.spec.ts', titles: ['d', 't > u']}), '[p] › a/b.spec.ts › d › t > u')
  for (const title of ['a › b', ' padded', '']) {
    assert.throws(() => testListLine({project: 'p', file: 'a.spec.ts', titles: [title]}), /can't name/u)
  }
})

test('parseShard reads current/total', () => {
  assert.deepEqual(parseShard('2/3'), {current: 2, total: 3})
  for (const shard of ['0/3', '4/3', '3', 'a/b']) assert.throws(() => parseShard(shard), /current\/total/u)
})
