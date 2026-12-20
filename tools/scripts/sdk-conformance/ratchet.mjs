// The gaps' ratchet: a gap can only be removed. Compared with the base revision's suite, a gap is new only for a case
// the base didn't have or an SDK it didn't run it in (a new case, family, tier or SDK); a gap for a case an SDK ran
// there would drop coverage, however the ceiling changed.
import {spawnSync} from 'node:child_process'
import {parse} from 'yaml'
import {baseRevision} from '../check-built-ins/base.mjs'

const fixtures = 'packages/schemas/fixtures'

/** `text` as JSON, or undefined when there is none. */
const json = text => (text === undefined ? undefined : JSON.parse(text))

/**
 * Each `<family>/<case>` an SDK ran in the base revision, by language, from the files `show` reads there (undefined
 * for one it doesn't have); undefined when the base had no suite.
 */
function ranInBase(show, languages) {
  const contract = json(show(`${fixtures}/sdk/contract.json`))
  if (!contract?.families) return undefined
  const ran = new Map()
  for (const language of languages) {
    const sdk = parse(show(`.sdks/${language}.yaml`) ?? 'null')
    if (!sdk) continue
    const tiers = new Set(['core', ...sdk.tiers])
    const keys = contract.families
      .filter(family => tiers.has(family.tier))
      .flatMap(family => {
        const cases = family.cases
          ? (json(show(`${fixtures}/${family.cases}`))?.cases ?? [])
          : contract.constants.map(({name}) => ({id: name}))
        return cases.map(({id}) => `${family.name}/${id}`)
      })
    ran.set(language, new Set(keys))
  }
  return ran
}

/** The gaps `gaps` adds for cases an SDK ran in the base revision, `base`, whose files `show` reads. */
export function addedGaps(gaps, base, show) {
  const before = json(show(`${fixtures}/sdk/gaps.json`))
  const ran = ranInBase(show, Object.keys(gaps.gaps))
  if (!before || !ran) return []
  return Object.entries(gaps.gaps).flatMap(([language, declared]) =>
    Object.keys(declared)
      .filter(key => !(key in (before.gaps[language] ?? {})) && ran.get(language)?.has(key))
      .map(
        key =>
          `gaps.json: ${language} adds a gap for ${key}, which it ran in ${base.slice(0, 12)}: a gap can only be removed, so make the case pass`,
      ),
  )
}

/** Runs Git in `root`: whether it succeeded, and what it wrote. */
function gitIn(root) {
  return (...args) => {
    const ran = spawnSync('git', args, {cwd: root, encoding: 'utf8'})
    return {ok: ran.status === 0, output: (ran.stdout ?? '').trim()}
  }
}

/**
 * The gaps added for cases an SDK ran in the base revision (`--base`, else as check-built-ins finds it), which only
 * shrink. Without a base it can't tell: a problem in CI, which must compare, and unchecked elsewhere.
 */
export function ratchet(gaps, root) {
  const git = gitIn(root)
  const base = baseRevision(git, process.argv, process.env)
  if (!base) {
    return process.env.CI ? ['No base revision to compare gaps.json with: fetch the base branch, or pass --base <revision>'] : []
  }
  // A base that isn't a commit here would read as one from before the suite, which allows any gap.
  if (!git('rev-parse', '--verify', '--quiet', `${base}^{commit}`).ok) {
    return [`The base revision ${base} isn't a commit here, so gaps.json can't be compared with it: fetch it, or pass another --base`]
  }
  return addedGaps(gaps, base, path => {
    const shown = git('show', `${base}:${path}`)
    return shown.ok ? shown.output : undefined
  })
}
