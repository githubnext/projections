import test from 'node:test'
import assert from 'node:assert/strict'
import {
  artifactPlan,
  prArtifactLinks,
  titledArtifactName,
  unpublishedArtifacts,
  unpublishedReasons,
  validArtifactSuffix,
} from '../src/pull-request/artifacts.mjs'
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
    {id: 'teams', title: 'Teams', status: 'changed', notable: true, prArtifact: page('teams')},
    // Still changed, but its page failed this time: its artifact stays.
    {id: 'services', title: 'Services', status: 'changed', notable: true},
    {id: 'stable', title: 'Stable', status: 'unchanged', notable: false},
    {id: 'gone', title: 'Gone', status: 'removed', notable: true, prArtifact: page('gone')},
    // Not compared this time, so not known to be unchanged: their artifacts stay too.
    {id: 'broken', title: 'Broken', status: 'failed', notable: false},
    {id: 'skipped', title: 'Skipped', status: 'not-produced', notable: false},
    {id: 'baseless', title: 'Baseless', status: 'unavailable', notable: false},
  ])
  const existing = [
    artifact('Teams projection', 1),
    artifact('Broken projection', 8),
    artifact('Skipped projection', 9),
    artifact('Baseless projection', 10),
    artifact('Services projection', 2),
    artifact('Stable projection', 3),
    // A person's, another workflow's and another configuration's, never touched.
    artifact('Stable projection', 4, 'octocat'),
    artifact('Coverage', 5),
    artifact('Stable projection for docs', 6),
    // A name no listed projection is given: maybe another configuration's.
    artifact('Unknown projection', 7),
  ]
  const plan = artifactPlan(index, existing, {prefix: 'projections', creator: bot})
  assert.deepEqual(
    plan.publish.map(item => item.name),
    ['Teams projection', 'Gone projection'],
  )
  assert.deepEqual(plan.prune, [{id: 'stable', name: 'Stable projection', number: 3}])
  assert.deepEqual(plan.skipped, [])
})

test("an artifact is named after its projection's title, as GitHub's names allow", () => {
  assert.equal(titledArtifactName('SDK API', 'self-sdk-api'), 'SDK API projection')
  // Characters GitHub doesn't allow become spaces, and a name starts and ends where GitHub's can; letters beyond ASCII stay.
  assert.equal(titledArtifactName('Routes: /api & (v2)', 'routes'), 'Routes api v2 projection')
  assert.equal(titledArtifactName('  «Café» modèles.  ', 'models'), 'Café modèles projection')
  assert.equal(titledArtifactName('Cafe\u0301', 'cafe'), 'Café projection', 'normalized, so the same title gives the same name')
  // A title that already ends with the word keeps it, in its own case, rather than doubling it.
  assert.equal(titledArtifactName('Code Projection', 'code'), 'Code Projection')
  assert.equal(titledArtifactName('projection', 'p'), 'projection')
  assert.equal(titledArtifactName('Reprojection', 'reprojection'), 'Reprojection projection')
  // Nothing usable left of the title, or none at all: its ID.
  for (const title of [undefined, '', '???', 42]) assert.equal(titledArtifactName(title, 'api-routes'), 'api-routes projection')
  assert.equal(titledArtifactName(undefined, 'trailing-'), 'trailing projection')
  // The configuration's suffix, then the ID that tells it from another projection with the same name.
  assert.equal(titledArtifactName('Code breakdown', 'self-code-breakdown', {suffix: 'for docs'}), 'Code breakdown projection for docs')
  assert.equal(
    titledArtifactName('Code breakdown', 'self-code-breakdown', {suffix: 'for docs', disambiguate: true}),
    'Code breakdown projection for docs - self-code-breakdown',
  )
  assert.equal(titledArtifactName('Code breakdown', 'trailing-', {disambiguate: true}), undefined, "an ID that can't end a name")
  assert.ok(validArtifactSuffix('') && validArtifactSuffix('for docs'))
  assert.ok(!validArtifactSuffix('(docs)') && !validArtifactSuffix('docs-') && !validArtifactSuffix('x'.repeat(51)))
  // A suffix can't make one configuration's names another's: for docs - api would be for docs' name for api.
  assert.equal(
    titledArtifactName('Shared', 'api', {suffix: 'for docs', disambiguate: true}),
    titledArtifactName('Shared', 'api', {suffix: 'for docs - api'}),
  )
  assert.ok(!validArtifactSuffix('for docs - api') && !validArtifactSuffix('Projection docs') && validArtifactSuffix('for docs-api'))
  // Nor can a title: a separator in it is a space, so ` - ` only ever comes before an ID.
  assert.equal(
    titledArtifactName('Shared', 'projection', {suffix: 'for docs', disambiguate: true}),
    'Shared projection for docs - projection',
  )
  assert.equal(titledArtifactName('Shared projection for docs - projection', 'x'), 'Shared projection for docs projection')
  assert.equal(titledArtifactName('Routes - v2 - - api', 'x'), 'Routes v2 api projection')
  assert.equal(titledArtifactName('Routes -projection', 'x'), 'Routes-projection')
})

test("a long title is shortened to fit GitHub's length limit, keeping the rest of the name whole", () => {
  const words = Array.from({length: 40}, (_, index) => `word${index}`).join(' ')
  const name = titledArtifactName(words, 'long', {suffix: 'for docs', disambiguate: true})
  assert.ok(name.length <= 231, `${name.length} characters`)
  assert.match(name, /^word0 word1 .* word\d+ projection for docs - long$/u, 'cut between words')
  const unbroken = titledArtifactName('x'.repeat(300), 'long')
  assert.equal(unbroken, `${'x'.repeat(220)} projection`)
  // A title's own closing "projection" stays whole too: only what comes before it is shortened.
  const suffix = 's'.repeat(50)
  const own = titledArtifactName(`${'x'.repeat(189)} Projection`, 'long', {suffix})
  assert.equal(own, `${'x'.repeat(169)} Projection ${suffix}`)
  assert.equal(own.length, 231)
})

test('projections whose titles give the same name each add their IDs, and a name still shared is skipped', () => {
  const index = comparison([
    {id: 'self-code-breakdown', title: 'Code breakdown', status: 'changed', notable: true, prArtifact: page('self-code-breakdown')},
    {id: 'code-breakdown', title: 'code BREAKDOWN', status: 'changed', notable: true, prArtifact: page('code-breakdown')},
    {id: 'sdk', title: 'SDK API', status: 'changed', notable: true, prArtifact: page('sdk')},
  ])
  const plan = artifactPlan(index, [], {prefix: 'projections', creator: bot})
  assert.deepEqual(
    plan.publish.map(item => item.name),
    ['Code breakdown projection - self-code-breakdown', 'code BREAKDOWN projection - code-breakdown', 'SDK API projection'],
  )
  // IDs that differ only in case can still give one name, ignoring case: neither is published over the other's.
  const clash = comparison([
    {id: 'Api', title: 'Same', status: 'changed', notable: true, prArtifact: page('Api')},
    {id: 'api', title: 'Same', status: 'changed', notable: true, prArtifact: page('api')},
  ])
  const clashed = artifactPlan(clash, [], {prefix: 'projections', creator: bot})
  assert.deepEqual(clashed.publish, [])
  assert.equal(clashed.skipped.length, 2)
  // Only an ID that can't end a name, with no other name to take, is skipped.
  const trailing = comparison([
    {id: 'trailing-', title: 'Same', status: 'changed', notable: true, prArtifact: page('trailing-')},
    {id: 'other', title: 'Same', status: 'changed', notable: true, prArtifact: page('other')},
  ])
  const skipped = artifactPlan(trailing, [], {prefix: 'projections', creator: bot})
  assert.deepEqual(
    skipped.publish.map(item => item.name),
    ['Same projection - other'],
  )
  assert.equal(skipped.skipped.length, 1)
})

test("a renamed projection's old artifact, and one named the way they were before, go once its new one is published", () => {
  const index = comparison([
    // The pull request renames it: its base's title named its artifact so far.
    {id: 'sdk', title: 'SDK API', baseTitle: 'Public API', status: 'redefined', notable: true, prArtifact: page('sdk')},
    {id: 'teams', title: 'Teams', status: 'changed', notable: true, prArtifact: page('teams')},
    {id: 'stable', title: 'Stable', status: 'unchanged', notable: false},
    // Still changes, but has no page this time: its old artifact stays until a new one replaces it.
    {id: 'services', title: 'Services', status: 'changed', notable: true},
    {id: 'broken', title: 'Broken', status: 'failed', notable: false},
    // Its old name reads as a new one, which could be another configuration's: it's left alone.
    {id: 'legacy-projection', title: 'Legacy', status: 'unchanged', notable: false},
  ])
  const existing = [
    artifact('Public API projection', 1),
    artifact('projections.teams', 2),
    artifact('projections.stable', 3),
    artifact('projections.services', 4),
    artifact('projections.broken', 5),
    // A person's in the old format, another prefix's, and an ID the index doesn't list: never touched.
    artifact('projections.legacy-projection', 10),
    artifact('projections.teams', 6, 'octocat'),
    artifact('coverage.teams', 7),
    artifact('projections.unlisted', 8),
    // Its current name, under another case: GitHub's artifact, updated in place, never removed.
    artifact('sdk api projection', 9),
  ]
  const plan = artifactPlan(index, existing, {prefix: 'projections', creator: bot})
  assert.deepEqual(
    plan.publish.map(item => item.name),
    ['SDK API projection', 'Teams projection'],
  )
  assert.deepEqual(plan.retire, [
    {id: 'sdk', name: 'Public API projection', number: 1, after: ['sdk']},
    {id: 'teams', name: 'projections.teams', number: 2, after: ['teams']},
  ])
  assert.deepEqual(plan.prune, [{id: 'stable', name: 'projections.stable', number: 3}])
})

test('a name two projections could have is removed only once neither still changes without a new artifact', () => {
  const index = comparison([
    // Both were named Shared before one was renamed: the old name could be either's, in any case.
    {id: 'one', title: 'Renamed', baseTitle: 'Shared', status: 'redefined', notable: true, prArtifact: page('one')},
    {id: 'two', title: 'shared', status: 'changed', notable: true},
    {id: 'three', title: 'Kept', baseTitle: 'Old', status: 'redefined', notable: true, prArtifact: page('three')},
    {id: 'four', title: 'Old', status: 'unchanged', notable: false},
  ])
  const existing = [artifact('Shared projection', 1), artifact('Old projection', 2)]
  const plan = artifactPlan(index, existing, {prefix: 'projections', creator: bot})
  assert.deepEqual(plan.retire, [{id: 'four', name: 'Old projection', number: 2, after: ['three']}])
  assert.deepEqual(plan.prune, [])
  // Both publishing, the old name goes once both have: the caller checks each projection in after.
  const both = comparison([
    {id: 'one', title: 'Renamed', baseTitle: 'Shared', status: 'redefined', notable: true, prArtifact: page('one')},
    {id: 'two', title: 'Shared', status: 'added', notable: true, prArtifact: page('two')},
  ])
  const retired = artifactPlan(both, existing, {prefix: 'projections', creator: bot})
  assert.deepEqual(
    retired.publish.map(item => item.name),
    ['Renamed projection', 'Shared projection - two'],
  )
  assert.deepEqual(retired.retire, [{id: 'one', name: 'Shared projection', number: 1, after: ['one', 'two']}])
})

test('a page is never published over an artifact another projection could keep, and nothing is claimed for a title no side had', () => {
  const index = comparison([
    // Renamed from Shared, but not drawn this time: its Shared projection artifact stays its own.
    {id: 'renamed', title: 'Renamed', baseTitle: 'Shared', status: 'redefined', notable: true},
    {id: 'shared', title: 'Shared', status: 'changed', notable: true, prArtifact: page('shared')},
    // Its base's title is its title: no name from its ID is its own.
    {id: 'sdk', title: 'Public API', status: 'unchanged', notable: false},
  ])
  const existing = [artifact('Shared projection', 1), artifact('sdk projection', 2), artifact('Public API projection', 3)]
  const plan = artifactPlan(index, existing, {prefix: 'projections', creator: bot})
  assert.deepEqual(
    plan.publish.map(item => item.name),
    ['Shared projection - shared'],
  )
  assert.deepEqual(plan.retire, [])
  assert.deepEqual(plan.prune, [{id: 'sdk', name: 'Public API projection', number: 3}])
})

test("each configuration's suffix keeps its artifacts apart from another's", () => {
  const index = comparison([
    {id: 'stable', title: 'Stable', status: 'unchanged', notable: false},
    {id: 'teams', title: 'Teams', status: 'changed', notable: true, prArtifact: page('teams')},
  ])
  const existing = [artifact('Stable projection', 1), artifact('Stable projection for docs', 2), artifact('Teams projection', 3)]
  const plan = artifactPlan(index, existing, {prefix: 'projections', suffix: 'for docs', creator: bot})
  assert.deepEqual(
    plan.publish.map(item => item.name),
    ['Teams projection for docs'],
  )
  assert.deepEqual(plan.retire, [])
  assert.deepEqual(plan.prune, [{id: 'stable', name: 'Stable projection for docs', number: 2}])
})

test('the comment links each published artifact, and only links into its own pull request', () => {
  const index = comparison([
    {id: 'teams', status: 'changed', notable: true, counts: {added: 1, removed: 0, modified: 0}, prArtifact: page('teams')},
    {id: 'services', status: 'added', notable: true},
  ])
  const base = `https://github.com/${repository}/pull/4/artifacts/`
  const links = prArtifactLinks(
    JSON.stringify([
      {id: 'teams', name: 'Teams projection', number: 7, url: `${base}7`},
      {id: 'services', name: 'Services projection', number: 8, url: 'https://example.com/8'},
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

test("the comment says which projections' artifacts weren't published this time, and why", () => {
  const index = comparison([
    {id: 'teams', status: 'changed', notable: true, counts: {added: 1, removed: 0, modified: 0}, prArtifact: page('teams')},
    {id: 'services', status: 'changed', notable: true, counts: {added: 1, removed: 0, modified: 0}, prArtifact: page('services')},
  ])
  const unpublished = unpublishedArtifacts(
    JSON.stringify([
      {id: 'services', name: 'Services projection', reason: 'GitHub answered 422'},
      // Not the artifact command's: an ID no projection can have, and no reason.
      {id: '../x', name: 'X projection', reason: 'GitHub answered 422'},
      {id: 'teams', name: 'Teams projection'},
    ]),
  )
  assert.deepEqual({...unpublished}, {services: 'GitHub answered 422'})
  const runUrl = `https://github.com/${repository}/actions/runs/300`
  const links = {teams: `https://github.com/${repository}/pull/4/artifacts/7`}
  const body = comparisonComment(index, {prArtifacts: links, prArtifactsUnpublished: unpublished, runUrl})
  assert.match(body, /\[Open in the Artifacts tab\]\(.*\/artifacts\/7\)/u)
  const note = `This run couldn't publish it to the Artifacts tab: GitHub answered 422. See the warning in the [comparison run](${runUrl}).`
  // Once, in the section of the projection it was for.
  assert.equal(body.split(note).length, 2)
  assert.ok(body.indexOf(note) > body.indexOf('#### <code>services</code>'))
  // A reason is text, shortened and escaped: it can't add a link.
  const long = unpublishedReasons({services: `[x](https://example.com) ${'y'.repeat(1000)}`})
  assert.ok(long.services.length < 1000)
  assert.doesNotMatch(comparisonComment(index, {prArtifactsUnpublished: long}), /\]\(https:\/\/example\.com\)/u)
  // A recorded comment's reasons are checked as the output's are.
  assert.deepEqual({...unpublishedReasons(['GitHub answered 422'])}, {})
  assert.equal(unpublishedArtifacts(''), undefined)
  assert.throws(() => unpublishedArtifacts('{}'), TypeError)
})

test('an index with a malformed pull request artifact is refused', () => {
  assert.throws(() =>
    comparison([{id: 'teams', status: 'changed', notable: true, prArtifact: {path: '../teams.html', sha256: 'ab'.repeat(32)}}]),
  )
})
