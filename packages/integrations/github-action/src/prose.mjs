// Reading prose: the human-readable text the CLI writes (diagnostics, notices, violation messages and why an exception
// rejected one) marks inline code with backticks, a backslash escaping a literal backtick or backslash. This is
// `@githubnext/projections-schemas`' `proseSpans` (src/index.ts); these scripts have no dependencies, so they keep this
// copy, which the tests hold to that one.

/** Splits prose into its human-language and inline-code runs, unescaping both: `[{text, code}]`. */
export function proseSpans(text) {
  const spans = []
  const push = (run, code) => {
    const last = spans.at(-1)
    if (!run && !code) return
    if (last && !last.code && !code) last.text += run
    else spans.push({text: run, code})
  }
  let current = ''
  let opening = -1
  let code = false
  for (let index = 0; index < text.length; index++) {
    const character = text[index]
    const next = text[index + 1]
    if (character === '\\' && (next === '`' || next === '\\')) {
      current += next
      index++
    } else if (character === '`') {
      if (code) {
        push(current, true)
        code = false
      } else {
        push(current, false)
        opening = index
        code = true
      }
      current = ''
    } else current += character
  }
  if (code) {
    // An unclosed backtick is literal: everything from it on is prose.
    push(
      `\`${proseSpans(text.slice(opening + 1).replaceAll('`', '\\`'))
        .map(span => span.text)
        .join('')}`,
      false,
    )
  } else push(current, false)
  return spans.filter(span => span.text !== '' || span.code)
}
