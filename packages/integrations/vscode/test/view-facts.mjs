// What the CLI says of two repositories (`GET /api/view?opening=local-edits&choices=true`), for tests of how the
// extension shows choices: it resolves and names them only from this. What the CLI decides is tested with it
// (`packages/cli/src/history/describe`).
const head = 'a'.repeat(40)
const base = 'b'.repeat(40)

/** A listed choice. */
export const listed = (id, name, pair, extra = {}) => ({
  id,
  name,
  detail: '',
  icon: 'git-compare',
  meaning: `${name}.`,
  fact: pair ? '' : 'unavailable',
  available: Boolean(pair),
  reason: pair ? null : 'not here',
  pair: pair ? {before: pair.before ?? null, after: pair.after} : null,
  selected: false,
  ...extra,
})

/** A description of `choice` (a listed one) as the folder's. */
export function described(choice, choices, extra = {}) {
  return {
    choice: {...choice, text: `${choice.name} · ${choice.detail}`, title: choice.name, size: null, pairTitle: null, automatic: true},
    pair: choice.pair,
    before: null,
    after: {
      ref: 'working-tree',
      kind: 'working-tree',
      name: 'Working tree',
      detail: '',
      text: 'Working tree',
      icon: 'edit',
      title: 'Working tree',
      commit: null,
      subject: null,
      date: null,
    },
    head: {commit: head, branch: null, dirty: true},
    base: {ref: 'main', commit: base, mergeBase: null, headMergeBase: base, ahead: null},
    uncommitted: {changed: 1, untracked: 1},
    commits: null,
    single: false,
    backwards: false,
    pinned: false,
    definition: {source: 'working-tree', revision: 'working-tree', text: "the working tree's"},
    modes: [],
    text: choice.name,
    choices,
    ...extra,
  }
}

/** A feature branch three commits ahead of main, with two uncommitted files, a v1.0 tag and a bookmark. */
const featureChoices = [
  listed(
    'now',
    'Current state',
    {after: 'working-tree'},
    {icon: 'eye', detail: 'your files as they are now', meaning: 'Each projection of your files as they are now, with nothing compared.'},
  ),
  listed(
    'uncommitted',
    'Uncommitted changes',
    {before: 'HEAD', after: 'working-tree'},
    {
      icon: 'edit',
      detail: 'last commit → your files · 2 files',
      fact: '2 files',
      meaning: 'What your uncommitted edits change: the last commit compared with your files.',
    },
  ),
  listed(
    'branch',
    'Branch changes',
    {before: base, after: 'working-tree'},
    {icon: 'git-branch', detail: 'main → your files · 3 commits + 2 uncommitted', fact: '3 commits'},
  ),
  listed(
    'last-commit',
    'Last commit',
    {before: 'HEAD~1', after: 'HEAD'},
    {icon: 'git-commit', detail: 'previous commit → last commit', fact: 'aaaaaaa'},
  ),
  listed('release', 'Since v1.0', {before: 'v1.0', after: 'HEAD'}, {icon: 'tag', detail: 'v1.0 → HEAD'}),
  listed('bookmark:auth-landed', 'Bookmark: Auth landed', {before: 'v1.0', after: base}, {icon: 'bookmark', fact: 'bbbbbbb'}),
]
export const featureView = described(featureChoices[2], featureChoices, {
  choice: {
    ...featureChoices[2],
    text: 'Branch changes · main → your files · 3 commits + 2 uncommitted',
    title: 'Branch changes',
    size: '3 commits + 2 uncommitted',
    pairTitle: null,
    automatic: true,
  },
})

/** On main, with one uncommitted file and nothing ahead: Branch changes and Release don't apply. */
const mainChoices = [
  listed('now', 'Current state', {after: 'working-tree'}, {icon: 'eye'}),
  listed('uncommitted', 'Uncommitted changes', {before: 'HEAD', after: 'working-tree'}, {icon: 'edit', fact: '1 file'}),
  listed('branch', 'Branch changes', undefined, {icon: 'git-branch', reason: "you're on main"}),
  listed('last-commit', 'Last commit', undefined, {icon: 'git-commit', reason: 'no earlier commit'}),
  listed('release', 'Release', undefined, {icon: 'tag', reason: 'no earlier tag'}),
]
export const mainView = described(mainChoices[1], mainChoices)
