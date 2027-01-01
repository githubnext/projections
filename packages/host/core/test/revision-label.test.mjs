import {test} from 'node:test'
import assert from 'node:assert/strict'
import {
  formatRevisionLabel,
  parseRevisionLabel,
  resolveHostMessages,
  revisionAge,
  revisionLabelName,
  revisionLabelText,
  revisionName,
} from '../dist/index.js'

test('a revision label is its name, detail and age, and reads back into them', () => {
  const label = formatRevisionLabel({name: 'main', detail: '"Add auth · login"', when: '2 days ago'})
  assert.equal(label, 'main · "Add auth · login" · 2 days ago')
  assert.deepEqual(parseRevisionLabel(label), {name: 'main', detail: '"Add auth · login"', subject: 'Add auth · login', when: '2 days ago'})
  assert.deepEqual(parseRevisionLabel('feature/x · 1a2b3c4d'), {name: 'feature/x', detail: '1a2b3c4d'})
  assert.deepEqual(parseRevisionLabel('Working tree'), {name: 'Working tree'})
  assert.equal(revisionLabelName('v3 · latest push'), 'v3')
})

test('a revision’s age is coarse, and absent without a date', () => {
  const now = Date.parse('2026-11-20T12:00:00Z')
  assert.equal(revisionAge('2026-11-20T11:59:30Z', now), 'just now')
  assert.equal(revisionAge('2026-11-20T11:55:00Z', now), '5 minutes ago')
  assert.equal(revisionAge('2026-11-18T12:00:00Z', now), '2 days ago')
  assert.equal(revisionAge(undefined, now), undefined)
  assert.equal(revisionAge('not a date', now), undefined)
})

test("a revision's facts word today's English label, byte for byte", () => {
  const now = Date.parse('2026-11-20T12:00:00Z')
  const commit = `57b6e797${'0'.repeat(32)}`
  const branch = {kind: 'branch', name: 'main', commit, subject: 'Add auth', date: '2026-11-18T12:00:00Z'}
  assert.equal(revisionLabelText(branch, undefined, now), 'main · "Add auth" · 2 days ago')
  // Without a subject, a named ref keeps its short commit beside it; a commit named by itself shows it once.
  assert.equal(
    revisionLabelText({kind: 'commit', name: 'HEAD~30', commit, date: '2026-11-20T11:00:00Z'}, undefined, now),
    'HEAD~30 · 57b6e797 · 1 hour ago',
  )
  assert.equal(revisionLabelText({kind: 'commit', name: '57b6e797', commit}, undefined, now), '57b6e797')
  // A commit named by any abbreviation of its hash is that commit, never a ref beside it; a short hex name is a ref.
  for (const name of ['57b6e79', '57B6E7970000', commit]) {
    assert.equal(revisionLabelText({kind: 'commit', name, commit}, undefined, now), name)
  }
  assert.equal(revisionLabelText({kind: 'branch', name: 'cafe', commit}, undefined, now), 'cafe · 57b6e797')
  // A branch or tag is a name, though it looks like its commit's hash.
  assert.equal(revisionLabelText({kind: 'branch', name: '57b6e79', commit}, undefined, now), '57b6e79 · 57b6e797')
  assert.equal(revisionLabelText({kind: 'tag', name: '57b6e797', commit}, undefined, now), '57b6e797 · 57b6e797')
  assert.equal(
    revisionLabelText({kind: 'working-tree', name: 'working-tree', uncommitted: true}, undefined, now),
    'Working tree · uncommitted changes',
  )
  assert.equal(revisionLabelText({kind: 'working-tree', name: 'working-tree', uncommitted: false}, undefined, now), 'Working tree')
  assert.equal(revisionAge('2026-11-19T12:00:00Z', now), '1 day ago')
})

test("a revision's facts word its label in the viewer's language, without reading any of it back", () => {
  const pl = {
    'revision.working-tree': 'Drzewo robocze',
    'revision.uncommitted': 'niezatwierdzone zmiany',
    'revision.subject': '„{$subject}”',
    'revision.separator': ' — ',
    'revision.just-now': 'przed chwilą',
    'revision.age': `.input {$count :integer}
.input {$unit :string}
.match $count $unit
one day {{{$count} dzień temu}}
* day {{{$count} dni temu}}
* * {{{$count} {$unit} temu}}`,
  }
  const words = resolveHostMessages(undefined, {locale: 'pl', catalogs: {pl}})
  const now = Date.parse('2026-11-20T12:00:00Z')
  const facts = {kind: 'branch', name: 'main', commit: '57b6e797', subject: 'Add auth', date: '2026-11-15T12:00:00Z'}
  assert.equal(revisionLabelText(facts, words, now), 'main — „Add auth” — 5 dni temu')
  assert.equal(revisionLabelText({...facts, date: '2026-11-19T12:00:00Z'}, words, now), 'main — „Add auth” — 1 dzień temu')
  assert.equal(revisionLabelText({...facts, date: '2026-11-20T11:59:59Z'}, words, now), 'main — „Add auth” — przed chwilą')
  assert.equal(
    revisionLabelText({kind: 'working-tree', name: 'working-tree', uncommitted: true}, words, now),
    'Drzewo robocze — niezatwierdzone zmiany',
  )
  assert.equal(revisionName({kind: 'working-tree', name: 'working-tree'}, words), 'Drzewo robocze')
})

test("a pair holds its sides' newest facts, so a pair that computes after they change keeps showing them", async () => {
  const {refreshesHeld} = await import('../dist/pair-sides.js')
  const compared = {status: 'compared'}
  // The first outcome settles, and is held with what its sides said.
  assert.equal(refreshesHeld(undefined, compared, false, 'main'), true)
  const held = {outcome: compared, said: 'main'}
  assert.equal(refreshesHeld(held, compared, false, 'main'), false)
  // A host words a side anew while the outcome stays: what's held is refreshed.
  assert.equal(refreshesHeld(held, compared, false, 'gałąź main'), true)
  // While a new pair computes, what's held stays as it was last said.
  assert.equal(refreshesHeld({outcome: compared, said: 'gałąź main'}, {status: 'computing'}, true, 'next'), false)
})

test("a side's label is the host's own, else its revision's, so a chip drawing a revision is named by it too", async () => {
  const {sideLabel} = await import('../dist/revision-label.js')
  const facts = {kind: 'branch', name: 'main', commit: `57b6e797${'0'.repeat(32)}`, subject: 'Add auth'}
  assert.equal(sideLabel('v1 · base', facts, 'Before'), 'v1 · base')
  assert.equal(sideLabel(undefined, facts, 'Before'), 'main · "Add auth"')
  assert.equal(sideLabel(undefined, undefined, 'After'), 'After')
  // A null label, which a ReactNode label may be, is no label.
  assert.equal(sideLabel(null, facts, 'Before'), 'main · "Add auth"')
  assert.equal(sideLabel(null, undefined, 'After'), 'After')
})
