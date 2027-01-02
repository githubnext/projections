// What each setup action a job that holds credentials may run must set to keep its caching off, and which actions
// restore or save a cache at all (tools/scripts/check-workflow-caches.mjs).

/**
 * The setup actions a credentialed job may run, by name (`owner/repo[/path]`, lowercase), each with what turns its
 * caching off, as read from its action.yml at the version .github/workflows/actions.lock holds: `off` names the inputs
 * it must set, and to what, and `unset` the inputs it must leave out (or empty), for an action whose caching is on only
 * when one is set. A setup action missing here fails until its cache inputs are read and it's added.
 */
export const setups = {
  // 6.5.0: `package-manager-cache` defaults to true, which caches npm once package.json names npm as its package
  // manager; `cache` names a package manager to cache.
  'actions/setup-node': {off: {'package-manager-cache': false}, unset: ['cache']},
  // 7.1.0: `cache` defaults to true.
  'actions/setup-go': {off: {cache: false}},
  // 6.1.0: `cache` defaults to false.
  'actions/setup-dotnet': {off: {cache: false}},
  // 1.349.0: `bundler-cache` defaults to false.
  'ruby/setup-ruby': {off: {'bundler-cache': false}},
  // 6.3.0: `cache` names a build tool to cache, and `cache-jdk` is on by default once `cache` is set.
  'actions/setup-java': {off: {'cache-jdk': false}, unset: ['cache']},
  // 7.1.0: `cache` names a package manager to cache; it has no switch to set off.
  'actions/setup-python': {unset: ['cache']},
  // 6.4.1: caching is on unless `cache-disabled` is true.
  'gradle/actions/setup-gradle': {off: {'cache-disabled': true}},
  // 1.24.1: no cache input.
  'erlef/setup-beam': {},
  // 4.0.1: no cache input.
  'hashicorp/setup-terraform': {},
}

/** An action's name without its ref, lowercase: `actions/cache/restore@v6` is `actions/cache/restore`. */
export function actionName(uses) {
  return uses.split('@')[0].toLowerCase()
}

/** Whether `name` restores or saves a cache: its repository's name says so (actions/cache, Swatinem/rust-cache). */
export function isCacheAction(name) {
  const [, repository = ''] = name.split('/')
  return repository.includes('cache')
}

/** Whether `name` is a setup action: its repository's name, or a part of its path, starts with `setup-`. */
export function isSetupAction(name) {
  return name
    .split('/')
    .slice(1)
    .some(part => part.startsWith('setup-'))
}

/** Whether an input's `value` is the literal `expected`: YAML's boolean, or the string Actions reads the same way. */
function literally(value, expected) {
  return value === expected || (typeof value === 'string' && value.trim().toLowerCase() === String(expected))
}

/** Whether an input is set to something: present, and neither null nor empty. */
function isSet(value) {
  return value !== undefined && value !== null && value !== ''
}

/**
 * How the action `name`, run with `inputs`, breaks the rule in a credentialed job: each problem's message, and the
 * input to point at (undefined for the `uses:` line). None when it doesn't.
 */
export function violations(name, inputs = {}) {
  const setup = Object.hasOwn(setups, name) ? setups[name] : undefined
  if (isCacheAction(name)) return [{input: undefined, message: `${name} restores or saves a cache`}]
  else if (setup === undefined && isSetupAction(name)) {
    const table = 'the setups table in tools/scripts/check-workflow-caches/setups.mjs'
    return [{input: undefined, message: `${name} isn't in ${table}: read its cache inputs at the locked version and add it`}]
  } else if (setup === undefined) return []
  const off = Object.entries(setup.off ?? {})
    .map(([input, value]) => ({input, value, written: spellings(inputs, input)}))
    .filter(({value, written}) => !written.length || written.some(key => !literally(inputs[key], value)))
    .map(({input, value, written}) => ({input: written[0], message: `${name} needs ${input}: ${value}`}))
  const unset = (setup.unset ?? []).flatMap(input =>
    spellings(inputs, input)
      .filter(key => isSet(inputs[key]))
      .map(key => ({input: key, message: `${name} sets ${key}, which turns its cache on`})),
  )
  return [...off, ...unset]
}

/** The keys of `inputs` that name `input`: Actions reads input names whatever their case. */
function spellings(inputs, input) {
  return Object.keys(inputs).filter(key => key.toLowerCase() === input)
}
