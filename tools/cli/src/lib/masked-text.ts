// Text GitHub Actions masks as a secret wherever it appears in a job, its outputs included. A release's notes reach its
// later jobs inside dist's manifest, the plan job's `val` output, and the runner drops an output it would mask ("Skip
// output 'val' since it may contain secret"): every job that reads the manifest then gets an empty string, so the
// release skips its builds and approval and fails at announce. v0.7.0-rc.1 did, over "Authorization: Bearer KEY".
// The changelog gate checks fragments and CHANGELOG.md with these rules, and `release-notes.mjs check` dist's manifest.
//
// The runner's own patterns aren't published. These cover what it masked (`Bearer` and the word after it) and the
// credential shapes it is likely to: a word of prose after "token" ("the link's token from a tab") passed unmasked.

/** One kind of text the runner masks, and how to say the same thing without it. */
interface MaskedRule {
  name: string
  pattern: RegExp
  instead: string
}

const rules: readonly MaskedRule[] = [
  {name: 'Bearer <token>', pattern: /\bbearer\s+\S/iu, instead: 'name the header instead (sent in the `Authorization` header)'},
  {
    name: 'Basic <credentials>',
    pattern: /\b[Aa]uthorization:\s*[Bb]asic\s+\S|\bBasic\s+[\d+/A-Za-z]{8,}={0,2}(?![\d+/=A-Za-z])/u,
    instead: 'name the header instead (sent in the `Authorization` header)',
  },
  {
    name: 'token <credential>',
    pattern: /\bauthorization:\s*token\s+\S|\btoken\s+[\w-]{20,}/iu,
    instead: 'name the header or the credential instead of quoting one',
  },
  {
    name: 'a GitHub token',
    pattern: /\b(?:gh[pousr]_|github_pat_)\w/u,
    instead: 'write a placeholder that is not shaped like a GitHub token (`<token>`)',
  },
]

/** Why GitHub Actions would mask `line`, or undefined when it wouldn't. */
export function maskedText(line: string): string | undefined {
  const rule = rules.find(candidate => candidate.pattern.test(line))
  if (!rule) return undefined
  const at = rule.pattern.exec(line)?.index ?? 0
  const found = /^\S+\s+\S+/u.exec(line.slice(at))?.[0] ?? line.slice(at)
  return `GitHub Actions masks ${rule.name} as a secret (${JSON.stringify(found)}), and a release whose notes hold it loses dist's manifest between its jobs and fails: ${rule.instead}`
}
