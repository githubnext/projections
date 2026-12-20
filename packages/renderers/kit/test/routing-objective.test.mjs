import {test} from 'node:test'
import assert from 'node:assert/strict'
import {accepts, better, none, noWorse} from '../dist/layout/routing/objective.js'

test('a rule tests its clauses in order and counts a term only when a clause reaches it', () => {
  const counted = []
  const count = (term, value) => () => {
    counted.push(term)
    return value
  }
  const rule = [none('converging'), noWorse('crossings')]
  assert.equal(accepts(rule, {crossings: 2}, {converging: count('converging', 1), crossings: count('crossings', 0)}), false)
  // Counting crosses routes, which spends the polish budget: the failed first clause leaves the second uncounted.
  assert.deepEqual(counted, ['converging'])
  assert.equal(accepts(rule, {crossings: 2}, {converging: 0, crossings: count('crossings', 2)}), true)
  // A count the budget ran out on fails the clause testing it.
  assert.equal(accepts([noWorse('crossings')], {crossings: 2}, {crossings: undefined}), false)
})

test('better compares ranks in order, a weighted sum as one rank, and length within its slack', () => {
  const order = [better('hidden', 'converging', 'length')]
  assert.equal(accepts(order, {hidden: 1, converging: 0, length: 0}, {hidden: 0, converging: 5, length: 99}), true)
  assert.equal(accepts(order, {hidden: 0, converging: 1, length: 0}, {hidden: 0, converging: 1, length: 0}), false)
  assert.equal(accepts(order, {hidden: 0, converging: 1, length: 10}, {hidden: 0, converging: 1, length: 9.5}, 1), false)
  assert.equal(accepts(order, {hidden: 0, converging: 1, length: 10}, {hidden: 0, converging: 1, length: 10.5}, -1), true)
  // Anything beats no score at all.
  assert.equal(accepts(order, undefined, {hidden: 9, converging: 9, length: 9}), true)
  const weighted = [
    better([
      ['converging', 1000],
      ['crossings', 1],
    ]),
  ]
  assert.equal(accepts(weighted, {converging: 1, crossings: 0}, {converging: 0, crossings: 999}), true)
  assert.equal(accepts(weighted, {converging: 0, crossings: 3}, {converging: 0, crossings: 3}), false)
})

test('every pass ranks the terms it compares in one order, the harms most harmful first, but those listed out of it', async () => {
  const {acceptance, harmOrder, outOfOrder} = await import('../dist/layout/routing/objective.js')
  const inOrder = rule =>
    rule.every(clause => {
      if (clause.test !== 'better') return true
      const ranks = clause.order.map(rank => (typeof rank === 'string' ? harmOrder.indexOf(rank) : -1))
      return ranks.every((rank, index) => rank >= 0 && (index === 0 || rank > ranks[index - 1]))
    })
  // The exceptions are exactly the comparisons out of order: one put in order leaves the list.
  assert.deepEqual(
    Object.keys(acceptance).filter(name => !inOrder(acceptance[name])),
    Object.keys(outOfOrder),
  )
})

test('ranked compares terms in the guide’s order of harms whatever order they are given in', async () => {
  const {ranked} = await import('../dist/layout/routing/objective.js')
  assert.deepEqual(ranked('length', 'crossings', 'alike', 'close', 'hidden', 'converging').order, [
    'hidden',
    'alike',
    'converging',
    'crossings',
    'close',
    'length',
  ])
  assert.deepEqual(ranked('length', 'alike', 'hidden').order, ['hidden', 'alike', 'length'])
})

test('a bundle order with fewer converging crossings wins however many crossing places it has, and ties go to fewer places', async () => {
  const {acceptance} = await import('../dist/layout/routing/objective.js')
  assert.equal(accepts(acceptance.bundleOrder, {converging: 1, crossings: 0}, {converging: 0, crossings: 5000}), true)
  assert.equal(accepts(acceptance.bundleOrder, {converging: 0, crossings: 0}, {converging: 1, crossings: 0}), false)
  assert.equal(accepts(acceptance.bundleOrder, {converging: 2, crossings: 7}, {converging: 2, crossings: 6}), true)
  assert.equal(accepts(acceptance.bundleOrder, {converging: 2, crossings: 6}, {converging: 2, crossings: 6}), false)
})
