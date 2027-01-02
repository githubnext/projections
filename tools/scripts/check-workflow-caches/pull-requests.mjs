// The pull-request rule of tools/scripts/check-workflow-caches.mjs: a job a pull request runs saves no cache. A pull
// request's own cache serves only its runs, and in the repository's 10 GB it pushes out main's, which every run
// restores: such a job restores main's caches (actions/cache/restore) and saves none.
import {isCacheAction, setups} from './setups.mjs'

/**
 * What keeps a term off on a pull request: it holds only away from one, or only on the default branch. Actions
 * expressions quote strings in single quotes only.
 */
const GUARD = /github\.event_name ?!= ?'pull_request'|github\.ref ?== ?'refs\/heads\/main'/gu

/** A term that is falsy wherever it is: `false`, or the empty string. */
const FALSY = /^(?:false|empty)$/u

/**
 * Whether the expression `text` is off on a pull request, read conservatively: every `||` branch is falsy there, a
 * falsy literal or a chain of `&&` terms one of which is a guard (`GUARD`). Anything it can't read so, a negation,
 * a parenthesized group, a double quote or a branch without a guard, isn't: `github.event_name != 'pull_request' ||
 * true` caches on every pull request, and a guard inside a string literal guards nothing. The node action's
 * `github.event_name != 'pull_request' && 'npm' || ''` is off.
 */
export function offOnPullRequests(text) {
  if (text === false) return true
  else if (typeof text !== 'string') return false
  const expression = text
    .trim()
    .replace(/^\$\{\{(.*)\}\}$/su, '$1')
    .replaceAll(/\s+/gu, ' ')
    .trim()
    // Each guard, then each string literal, becomes one token, so no operator inside a literal splits it.
    .replaceAll(GUARD, 'guard')
    .replaceAll("''", 'empty')
    .replaceAll(/'[^']*'/gu, 'literal')
    // A call whose arguments hold no operator or group, such as cancelled() or contains(inputs.part, 'upgrade'), is one
    // term of its chain.
    .replaceAll(/[A-Za-z_][\w.]*\([^()!&|]*\)/gu, 'call')
  // A negation of anything but such a call, a parenthesized group, or a quote Actions doesn't read, is read as on.
  if (/!(?!=|call)/u.test(expression) || /[()"']/u.test(expression)) return false
  return expression
    .split('||')
    .map(branch => branch.trim())
    .every(branch => FALSY.test(branch) || branch.split('&&').some(term => term.trim() === 'guard'))
}

/**
 * The setup actions whose caching is on by default, each with the inputs that do it and the value that turns it off, as
 * read from its action.yml at the locked version (see the setups table): setup-node 6.5.0's `package-manager-cache`
 * caches once package.json names npm, and setup-go 7.1.0's `cache` defaults to true.
 */
const SAVES_BY_DEFAULT = {
  'actions/setup-node': {'package-manager-cache': false},
  'actions/setup-go': {cache: false},
}

/** The value of `inputs`' `input`, whatever its case: Actions reads input names so. */
function input(inputs, name) {
  const key = Object.keys(inputs).find(candidate => candidate.toLowerCase() === name)
  return key === undefined ? {key: undefined, value: undefined} : {key, value: inputs[key]}
}

/** Whether an input's `value` is the literal `expected`: YAML's boolean, or the string Actions reads the same way. */
function literally(value, expected) {
  return value === expected || (typeof value === 'string' && value.trim().toLowerCase() === String(expected))
}

/**
 * How the step that runs action `name` with `inputs` saves a cache on a pull request, one problem each with the input
 * to point at (undefined for the `uses:` line). `gated` is whether an `if` around it, its own or its composite
 * action's caller's, already keeps it off pull requests.
 */
export function pullRequestSaves(name, inputs = {}, gated = false) {
  if (gated || name === 'actions/cache/restore') return []
  else if (name === 'swatinem/rust-cache') {
    const {key, value} = input(inputs, 'save-if')
    return offOnPullRequests(value) ? [] : [{input: key, message: `${name} saves on a pull request: set save-if to run only on main`}]
  } else if (isCacheAction(name)) {
    return [
      {input: undefined, message: `${name} saves on a pull request: restore with actions/cache/restore there, and save only away from one`},
    ]
  }
  const setup = Object.hasOwn(setups, name) ? setups[name] : undefined
  if (setup === undefined || savesNothing(name, inputs)) return []
  const problem = (key, change) => ({input: key, message: `${name} saves its cache on a pull request: ${change}`})
  // An input whose default saves a cache, left as it is or set on: the setups table's `off` value turns it off.
  const byDefault = Object.entries(SAVES_BY_DEFAULT[name] ?? {}).flatMap(([name_, expected]) => {
    const {key, value} = input(inputs, name_)
    return literally(value, expected) || offOnPullRequests(value) ? [] : [problem(key, `set ${name_} to ${expected} there`)]
  })
  // An input whose default is off, set on: anything but the setups table's `off` value.
  const setOn = Object.entries(setup.off ?? {}).flatMap(([name_, expected]) => {
    const {key, value} = input(inputs, name_)
    const unset = value === undefined || value === null || value === ''
    return unset || Object.hasOwn(SAVES_BY_DEFAULT[name] ?? {}, name_) || literally(value, expected) || offOnPullRequests(value)
      ? []
      : [problem(key, `set ${name_} to ${expected} there, or leave it out`)]
  })
  // An input that turns caching on when set, such as the package manager `cache` names.
  const unset = (setup.unset ?? []).flatMap(name_ => {
    const {key, value} = input(inputs, name_)
    return value === undefined || value === null || value === '' || offOnPullRequests(value)
      ? []
      : [problem(key, `set ${name_} only away from one`)]
  })
  return [...byDefault, ...setOn, ...unset, ...(name === 'gradle/actions/setup-gradle' ? gradleSaves(inputs, problem) : [])]
}

/** Whether a workflow runs on a pull request's own events: its `on` names pull_request. */
export function runsOnPullRequests(workflow) {
  const on = workflow?.on
  if (typeof on === 'string') return on === 'pull_request'
  else if (Array.isArray(on)) return on.includes('pull_request')
  else return Boolean(on && typeof on === 'object' && Object.hasOwn(on, 'pull_request'))
}

/**
 * How setup-gradle (6.5.0) saves on a pull request: it saves only on the default branch unless `cache-read-only` is set
 * to anything but true, or `cache-write-only`, which overrides it, to anything but false; `cache-disabled: true` turns
 * caching off whatever they say.
 */
function gradleSaves(inputs, problem) {
  if (literally(input(inputs, 'cache-disabled').value, true)) return []
  const readOnly = input(inputs, 'cache-read-only')
  const writeOnly = input(inputs, 'cache-write-only')
  return [
    ...(readOnly.value === undefined || literally(readOnly.value, true) ? [] : [problem(readOnly.key, 'leave cache-read-only out')]),
    ...(writeOnly.value === undefined || literally(writeOnly.value, false) ? [] : [problem(writeOnly.key, 'leave cache-write-only out')]),
  ]
}

/**
 * Whether the setup action `name` restores its cache and saves none, as `inputs` say: setup-java 6.3.0 skips every save
 * with `cache-read-only: true`.
 */
function savesNothing(name, inputs) {
  return name === 'actions/setup-java' && literally(input(inputs, 'cache-read-only').value, true)
}
