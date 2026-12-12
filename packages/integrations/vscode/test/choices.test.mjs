// Unit tests of what a projection tab looks at (`choices/`): a choice → its pair, its name and detail, and a pair →
// the choice it is, all looked up in the CLI's description (`GET /api/view`); loaded from source with Node's type
// stripping. What the CLI decides is tested with it (`packages/cli/src/history/describe`).
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {isChoice, pairChoiceId, pairOf, sameChoice} from '../src/choices/model.ts'
import {effectiveChoice, identifyPair, resolveChoice, unavailableReason} from '../src/choices/resolve.ts'
import {choiceFact, choiceIcon, choiceName, choiceSize, choiceText} from '../src/choices/names.ts'
import {visibleChoices} from '../src/choices/listing.ts'
import {statusText} from '../src/projections/rows.ts'
import {latestView} from '../src/folder-model/view.ts'

const head = 'a'.repeat(40)
const base = 'b'.repeat(40)
/** A listed choice, as `GET /api/view?choices=true` lists it. */
const listed = (id, name, pair, extra = {}) => ({
  id,
  name,
  detail: '',
  icon: 'git-compare',
  meaning: `${name}.`,
  fact: '',
  available: Boolean(pair),
  reason: pair ? null : 'not here',
  pair: pair ? {before: pair.before ?? null, after: pair.after} : null,
  selected: false,
  ...extra,
})
/**
 * A feature branch three commits ahead of main, with two uncommitted files, a v1.0 tag and a bookmark, as the CLI
 * describes it (`GET /api/view`): the extension resolves and names choices only from this.
 */
const feature = {
  head,
  branch: 'feature/auth',
  defaultBranch: 'main',
  mergeBase: base,
  dirty: true,
  suggestions: [],
  bookmarks: [],
  view: {
    choice: {
      id: 'branch',
      name: 'Branch changes',
      detail: 'main → your files · 3 commits + 2 uncommitted',
      text: 'Branch changes · main → your files · 3 commits + 2 uncommitted',
      icon: 'git-branch',
      title: 'Branch changes',
      meaning: 'What your branch changes.',
      fact: '3 commits',
      size: '3 commits + 2 uncommitted',
      pairTitle: null,
      automatic: true,
    },
    pair: {before: base, after: 'working-tree'},
    choices: [
      listed('now', 'Current state', {after: 'working-tree'}, {icon: 'eye', detail: 'your files as they are now'}),
      listed('uncommitted', 'Uncommitted changes', {before: 'HEAD', after: 'working-tree'}, {fact: '2 files'}),
      listed('branch', 'Branch changes', {before: base, after: 'working-tree'}, {fact: '3 commits'}),
      listed('last-commit', 'Last commit', {before: 'HEAD~1', after: 'HEAD'}),
      listed('release', 'Since v1.0', {before: 'v1.0', after: 'HEAD'}),
      listed('bookmark:auth-landed', 'Bookmark: Auth landed', {before: 'v1.0', after: base}),
    ],
  },
}
/** On main, where Branch changes and Release don't apply. */
const main = {
  ...feature,
  branch: 'main',
  mergeBase: undefined,
  view: {
    ...feature.view,
    choice: {...feature.view.choice, id: 'now', name: 'Current state', detail: 'your files as they are now', automatic: true},
    pair: {before: null, after: 'working-tree'},
    choices: [
      listed('now', 'Current state', {after: 'working-tree'}),
      listed('branch', 'Branch changes', undefined, {reason: "you're on main"}),
      listed('release', 'Release', undefined, {reason: 'no earlier tag'}),
    ],
  },
}

test('a choice resolves to the pair the CLI resolved it to, or says why not', () => {
  assert.deepEqual(resolveChoice({id: 'now'}, feature), {after: 'working-tree'})
  assert.deepEqual(resolveChoice({id: 'branch'}, feature), {before: base, after: 'working-tree'})
  assert.deepEqual(resolveChoice({id: 'release'}, feature), {before: 'v1.0', after: 'HEAD'})
  assert.deepEqual(resolveChoice({id: 'bookmark:auth-landed'}, feature), {before: 'v1.0', after: base})
  const pr = {id: 'pr:12', pair: {before: base, after: head}, title: '#12 Fix login'}
  assert.deepEqual(resolveChoice(pr, feature), pr.pair)
  assert.deepEqual(resolveChoice({id: 'custom', pair: {before: 'main', after: 'HEAD'}}, feature), {before: 'main', after: 'HEAD'})
  assert.equal(resolveChoice({id: 'branch'}, main), undefined)
  assert.equal(unavailableReason({id: 'branch'}, main), "you're on main")
  assert.equal(unavailableReason({id: 'release'}, main), 'no earlier tag')
  assert.equal(resolveChoice({id: 'bookmark:gone'}, feature), undefined)
  assert.equal(unavailableReason({id: 'uncommitted'}, feature), undefined)
})

test('the folder shows the choice the CLI resolved: the remembered one, else its opening choice', () => {
  assert.deepEqual(effectiveChoice(undefined, feature), {
    choice: {id: 'branch'},
    pair: {before: base, after: 'working-tree'},
    automatic: true,
  })
  const remembered = {...feature, view: {...feature.view, choice: {...feature.view.choice, automatic: false}}}
  assert.deepEqual(effectiveChoice({id: 'branch'}, remembered), {
    choice: {id: 'branch'},
    pair: {before: base, after: 'working-tree'},
    automatic: false,
  })
  // Back on main, Branch changes doesn't apply: the CLI fell back to the opening choice.
  assert.deepEqual(effectiveChoice({id: 'branch'}, main), {choice: {id: 'now'}, pair: {after: 'working-tree'}, automatic: true})
})

test('a pair is the listed choice that resolves to it, else a custom pair', () => {
  assert.deepEqual(identifyPair({after: 'working-tree'}, feature), {id: 'now'})
  assert.deepEqual(identifyPair({before: 'HEAD', after: 'working-tree'}, feature), {id: 'uncommitted'})
  assert.deepEqual(identifyPair({before: 'v1.0', after: base}, feature), {id: 'bookmark:auth-landed'})
  assert.deepEqual(identifyPair({before: 'main', after: 'HEAD'}, feature), {id: 'custom', pair: {before: 'main', after: 'HEAD'}})
  assert.equal(sameChoice({id: 'custom', pair: {before: 'a', after: 'b'}}, {id: 'custom', pair: {before: 'a', after: 'b'}}), true)
  assert.equal(sameChoice({id: 'custom', pair: {before: 'a', after: 'b'}}, {id: 'custom', pair: {before: 'b', after: 'a'}}), false)
})

test('a choice is named as the CLI names it, never by the extension', () => {
  assert.equal(choiceText({id: 'branch'}, feature), 'Branch changes · main → your files · 3 commits + 2 uncommitted')
  assert.equal(choiceSize(feature), '3 commits + 2 uncommitted')
  assert.equal(choiceName({id: 'release'}, feature), 'Since v1.0')
  assert.equal(choiceIcon({id: 'now'}, feature), 'eye')
  assert.equal(choiceFact({id: 'uncommitted'}, feature), '2 files')
  // A pinned tab's choice, from the description the CLI gave for it.
  const pinned = {
    ...feature.view,
    choice: {...feature.view.choice, id: 'pr:12', name: 'PR #12', detail: '#12 Fix login · main → fix-login'},
  }
  assert.equal(choiceText({id: 'pr:12', pair: {before: base, after: head}}, feature, pinned), 'PR #12 · #12 Fix login · main → fix-login')
  // Before the CLI has named it: its title, else two revisions, and no detail.
  const a = 'a1b2c3d4'.padEnd(40, '0')
  const pair = {id: pairChoiceId({before: a, after: base})}
  assert.equal(pair.id, `pair:${a}..${base}`)
  assert.deepEqual(resolveChoice(pair, feature), {before: a, after: base})
  assert.equal(choiceName({...pair, title: 'Add auth package'}, feature), 'Add auth package')
  assert.equal(choiceText({id: 'custom', pair: {before: 'x', after: 'y'}}, feature), 'Two revisions')
  assert.ok(isChoice(pair))
})

test('remembered choices are checked before use', () => {
  assert.equal(isChoice({id: 'branch'}), true)
  assert.equal(isChoice({id: 'bookmark:auth-landed'}), true)
  assert.equal(isChoice({id: 'custom', pair: {before: 'a', after: 'b'}}), true)
  assert.equal(isChoice({id: 'custom'}), false)
  assert.equal(isChoice({id: 'pr:x', pair: {after: 'b'}}), false)
  assert.equal(isChoice({id: 'something-else'}), false)
  assert.equal(isChoice(null), false)
})

test('a pair identity splits at its last `..` that leaves an after', () => {
  assert.deepEqual(pairOf('pair:main..HEAD'), {before: 'main', after: 'HEAD'})
  assert.deepEqual(pairOf('pair:..HEAD'), {after: 'HEAD'})
  assert.deepEqual(pairOf('pair:a..b..c'), {before: 'a..b', after: 'c'})
  assert.deepEqual(pairOf('pair:a..b..'), {before: 'a', after: 'b..'})
  for (const id of ['pair:a..', 'pair:..', 'pair:ab', 'pr:1']) assert.equal(pairOf(id), undefined, id)
  assert.equal(isChoice({id: 'pair:a..'}), false)
})

test('a row on Now says whether it was extracted, not how much changed', () => {
  assert.equal(statusText({executionAuthorized: true, single: true}), 'not extracted')
  assert.equal(statusText({executionAuthorized: true, single: true, summary: {status: 'extracting'}}), 'extracting…')
  assert.equal(statusText({executionAuthorized: true, single: true, summary: {status: 'ok'}}), 'extracted')
  assert.equal(
    statusText({executionAuthorized: true, summary: {status: 'ok', comparison: {compared: true, rows: 3, changes: {added: 7}}}}),
    '7 changes',
  )
})

test('the Viewing quick pick lists equivalent choices once, the selected one always', () => {
  const all = ['now', 'uncommitted', 'branch', 'last-commit', 'release']
  const ids = (facts, selected) =>
    visibleChoices(
      all.map(id => ({id})),
      facts,
      selected,
    ).map(choice => choice.id)
  // A branch ahead of main: Branch changes differs from Uncommitted changes, so both show.
  assert.deepEqual(ids(feature), all)
  // On main, nothing ahead: Branch changes (no merge base) is Uncommitted changes, so it is left out.
  const choices = [
    listed('now', 'Current state', {after: 'working-tree'}),
    listed('uncommitted', 'Uncommitted changes', {before: 'HEAD', after: 'working-tree'}),
    listed('branch', 'Branch changes', undefined, {reason: "you're on main"}),
    listed('last-commit', 'Last commit', {before: 'HEAD~1', after: 'HEAD'}),
    listed('release', 'Release', undefined),
  ]
  const onMain = {...main, view: {...main.view, choices}}
  assert.deepEqual(ids(onMain), ['now', 'uncommitted', 'last-commit', 'release'])
  // A branch with no commits ahead (its merge base is HEAD): the CLI resolves Branch changes to HEAD's commit, the same.
  const fresh = {
    ...onMain,
    view: {
      ...onMain.view,
      choices: choices.map(item =>
        item.id === 'branch' ? listed('branch', 'Branch changes', {before: head, after: 'working-tree'}) : item,
      ),
    },
  }
  assert.deepEqual(ids(fresh), ['now', 'uncommitted', 'last-commit', 'release'])
  // Selected, it stays, in place of its equivalent.
  assert.deepEqual(ids(fresh, {id: 'branch'}), ['now', 'branch', 'last-commit', 'release'])
})

test("a refresh's answer for a choice the person has since replaced never undoes their pick", () => {
  const old = {id: 'now'}
  const picked = {id: 'branch'}
  const answered = main.view
  const held = feature.view
  assert.equal(latestView({asked: old, remembered: picked, answered, held}), held)
  assert.equal(latestView({asked: picked, remembered: picked, answered, held}), answered)
})
