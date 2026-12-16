import test from 'node:test'
import assert from 'node:assert/strict'
import {artifactPlan, prArtifactLinks} from '../src/pull-request/artifacts.mjs'
import {checkIndex, comparisonComment} from '../src/pull-request/comment.mjs'

const sha = character => character.repeat(40)
const repository = 'octo-org/delivery'
const page = id => ({path: `pr-artifacts/${id}.html`, sha256: 'ab'.repeat(32)})
const comparison = projections =>
  checkIndex({
    format: 'projections.pull-request-comparison',
    version: 0,
    repository,
    number: 4,
    base: {revision: sha('b'), ref: 'main', run: 1},
    head: {revision: sha('c'), head: sha('d'), run: 2},
    projections,
  })
const bot = 'github-actions[bot]'
const artifact = (name, number, login = bot) => ({name, number, creator: {login}})

test('the artifact command publishes each page and removes only its own artifacts for projections that stopped changing', () => {
  const index = comparison([
    {id: 'teams', status: 'changed', notable: true, prArtifact: page('teams')},
    // Still changed, but its page failed this time: its artifact stays.
    {id: 'services', status: 'changed', notable: true},
    {id: 'stable', status: 'unchanged', notable: false},
    {id: 'gone', status: 'removed', notable: true, prArtifact: page('gone')},
    // Not compared this time, so not known to be unchanged: their artifacts stay too.
    {id: 'broken', status: 'failed', notable: false},
    {id: 'skipped', status: 'not-produced', notable: false},
    {id: 'baseless', status: 'unavailable', notable: false},
  ])
  const existing = [
    artifact('projections.teams', 1),
    artifact('projections.broken', 8),
    artifact('projections.skipped', 9),
    artifact('projections.baseless', 10),
    artifact('projections.services', 2),
    artifact('projections.stable', 3),
    // A person's, another workflow's and another configuration's, never touched.
    artifact('projections.stable', 4, 'octocat'),
    artifact('coverage.stable', 5),
    artifact('projections.extra.stable', 6),
    // Not listed at all: maybe another configuration's whose prefix starts with this one.
    artifact('projections.unknown', 7),
  ]
  const plan = artifactPlan(index, existing, {prefix: 'projections', creator: bot})
  assert.deepEqual(
    plan.publish.map(item => item.name),
    ['projections.teams', 'projections.gone'],
  )
  assert.deepEqual(plan.prune, [{id: 'stable', name: 'projections.stable', number: 3}])
  assert.deepEqual(plan.skipped, [])
})

test('a projection that can end no artifact name is skipped, not published', () => {
  const index = comparison([{id: 'trailing-', status: 'changed', notable: true, prArtifact: page('trailing-')}])
  const plan = artifactPlan(index, [], {prefix: 'projections', creator: bot})
  assert.deepEqual(plan.publish, [])
  assert.equal(plan.skipped.length, 1)
})

test('the comment links each published artifact, and only links into its own pull request', () => {
  const index = comparison([
    {id: 'teams', status: 'changed', notable: true, counts: {added: 1, removed: 0, modified: 0}, prArtifact: page('teams')},
    {id: 'services', status: 'added', notable: true},
  ])
  const base = `https://github.com/${repository}/pull/4/artifacts/`
  const links = prArtifactLinks(
    JSON.stringify([
      {id: 'teams', name: 'projections.teams', number: 7, url: `${base}7`},
      {id: 'services', name: 'projections.services', number: 8, url: 'https://example.com/8'},
    ]),
    {server: 'https://github.com', repository, number: 4},
  )
  assert.deepEqual({...links}, {teams: `${base}7`})
  const body = comparisonComment(index, {prArtifacts: links})
  assert.match(body, new RegExp(`\\[Open in the Artifacts tab\\]\\(${base}7\\)`, 'u'))
  assert.equal(body.match(/Artifacts tab/gu).length, 1)
  // A projection named like an object's own property has no link without an artifact.
  const named = comparison([{id: 'constructor', status: 'changed', notable: true, counts: {added: 1, removed: 0, modified: 0}}])
  const none = prArtifactLinks('[]', {server: 'https://github.com', repository, number: 4})
  assert.doesNotMatch(comparisonComment(named, {prArtifacts: none}), /Artifacts tab/u)
  assert.doesNotMatch(comparisonComment(named, {prArtifacts: {}}), /Artifacts tab/u)
  // Anything but the artifact command's output is the workflow's mistake, said so rather than taken for no artifacts.
  assert.throws(() => prArtifactLinks('not json', {server: 'https://github.com', repository, number: 4}), SyntaxError)
  assert.throws(() => prArtifactLinks('{}', {server: 'https://github.com', repository, number: 4}), TypeError)
})

test('an index with a malformed pull request artifact is refused', () => {
  assert.throws(() =>
    comparison([{id: 'teams', status: 'changed', notable: true, prArtifact: {path: '../teams.html', sha256: 'ab'.repeat(32)}}]),
  )
})
