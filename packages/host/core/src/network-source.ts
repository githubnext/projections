// Where a side came from when the CLI downloaded it from the network, in the words every host shows (no surprise
// network use, docs/runner/network.md): "CI run 4242 of owner/repo, downloaded just now", or "…, downloaded 18 Dec,
// from the cache". The CLI records the download in an extraction's `provenance.execution.fetched`.

/** How a download's day is said: "18 Dec", in UTC, as the CLI records it. */
const sameYear = new Intl.DateTimeFormat('en-GB', {day: 'numeric', month: 'short', timeZone: 'UTC'})
/** A day in another year than now's: "18 Dec 2025". */
const otherYear = new Intl.DateTimeFormat('en-GB', {day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC'})

/** A record's field, when it is an object's. */
function field(value: unknown, key: string): unknown {
  return typeof value === 'object' && value !== null ? Reflect.get(value, key) : undefined
}

/** When it was downloaded, said: "just now" when this run did, else its day and "from the cache". */
function downloaded(fetched: unknown, now: Date): string | undefined {
  const at = field(fetched, 'at')
  if (typeof at !== 'string') return undefined
  if (field(fetched, 'now') === true) return 'downloaded just now'
  const day = new Date(at)
  if (Number.isNaN(day.getTime())) return undefined
  const format = day.getUTCFullYear() === now.getUTCFullYear() ? sameYear : otherYear
  return `downloaded ${format.format(day)}, from the cache`
}

/**
 * Where `document` came from when the CLI downloaded it from CI: "CI run 4242 of owner/repo, downloaded just now". None
 * for one extracted here, or imported from a directory.
 */
export function networkSource(document: unknown, now: Date = new Date()): string | undefined {
  const execution = field(field(document, 'provenance'), 'execution')
  if (field(execution, 'source') !== 'ci') return undefined
  const when = downloaded(field(execution, 'fetched'), now)
  if (!when) return undefined
  const ci = field(execution, 'ci')
  const run = field(ci, 'run')
  const repository = field(ci, 'repository')
  const origin = typeof repository === 'string' ? ` of ${repository}` : ''
  return `CI run ${typeof run === 'number' ? String(run) : '?'}${origin}, ${when}`
}

/** Each side's {@link networkSource}, labelled ("Base: CI run 4242 of owner/repo, downloaded just now"), for those that have one. */
export function networkSources(sides: readonly {label: string; document: unknown}[], now: Date = new Date()): string[] {
  return sides.flatMap(({label, document}) => {
    const source = networkSource(document, now)
    return source ? [`${label}: ${source}`] : []
  })
}
