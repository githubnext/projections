// Text as it starts a sentence or a label.

/** Names written in lowercase even at the start of a sentence: tools whose own spelling is lowercase (`npm`, not `Npm`). */
const lowercaseNames = new Set(['npm', 'pnpm', 'npx', 'kubectl', 'systemd'])

/**
 * Text as it starts a sentence or a label: its first letter capitalized (`data source` → `Data source`), unless its
 * first word is a name written in lowercase (`npm package` stays `npm package`; see `lowercaseNames`).
 */
export function sentenceCase(text: string): string {
  const first = /^[^\s\-_.:/]*/u.exec(text)![0]
  return lowercaseNames.has(first) ? text : text.charAt(0).toUpperCase() + text.slice(1)
}
