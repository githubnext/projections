// Which secrets a job's expressions read, for tools/scripts/check-workflow-caches.mjs: a job that reads one holds
// credentials.

/**
 * An Actions expression, `${{ … }}`, whose string literals may hold `}}`. A quote written '' inside a literal reads as
 * two literals side by side, which skips the same text.
 */
const actionsExpression = /\$\{\{(?:'[^']*'|[^'}]|\}(?!\}))*\}\}/gu

/**
 * A reference to the secrets context in an expression: `secrets.NAME`, `secrets['NAME']`, `secrets.*`, `secrets[…]`
 * with a computed key, or the whole context (`toJSON(secrets)`). A property of another context, such as
 * `inputs.secrets` or `inputs . secrets`, isn't one. Context names are case-insensitive, so `SECRETS.NAME` is one too.
 */
const secretReference = /(?<![\w-])(?<!\.\s*)secrets(?![\w-])(?:\s*\.\s*([\w-]+|\*)|\s*\[\s*'((?:[^']|'')*)'\s*\]|\s*(\[))?/giu

/**
 * A string literal in an expression, single-quoted with '' for a quote, and whether it keys the secrets context (not a
 * property named `secrets` of another one).
 */
const stringLiteral = /((?<![\w-])(?<!\.\s*)secrets\s*\[\s*)?'(?:[^']|'')*'/giu

/** `expression` with its string literals emptied, all but a secret's literal key: their text is no reference. */
function withoutLiterals(expression) {
  return expression.replaceAll(stringLiteral, (literal, key) => (key === undefined ? "''" : literal))
}

/** How a secret reference reads: `secrets.NAME`, `secrets.*`, `secrets[…]`, or `secrets` for the whole context. */
function secretLabel(name, index) {
  if (name !== undefined) return `secrets.${name}`
  else if (index !== undefined) return 'secrets[…]'
  else return 'secrets'
}

/** The secrets `values` (a job, say) read in their expressions, the workflow's own token aside. */
export function secretsRead(...values) {
  const labels = new Set()
  const visit = value => {
    if (typeof value === 'string') {
      for (const [expression] of value.matchAll(actionsExpression)) {
        for (const [, property, key, index] of withoutLiterals(expression).matchAll(secretReference)) {
          const name = property ?? key?.replaceAll("''", "'")
          // Property names are case-insensitive: secrets.github_token is the workflow's token too.
          if (name?.toUpperCase() !== 'GITHUB_TOKEN') labels.add(secretLabel(name, index))
        }
      }
    } else if (value && typeof value === 'object') {
      Object.values(value).forEach(visit)
    }
  }
  values.forEach(visit)
  return [...labels]
}
