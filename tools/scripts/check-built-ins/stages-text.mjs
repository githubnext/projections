// Text helpers the stage rules' readers share (see stages.mjs).

/** The 1-based line of the index `at` in `text`. */
export const lineAt = (text, at) => text.slice(0, at).split('\n').length

/** The index past the `close` that matches the `open` at `at`. The `>` of an arrow (`->`, `=>`) never closes a `<`. */
export function matching(text, at, open, close) {
  let depth = 0
  for (let index = at; index < text.length; index++) {
    const character = text[index]
    const arrow = open === '<' && character === '>' && (text[index - 1] === '-' || text[index - 1] === '=')
    if (character === open) depth++
    else if (character === close && !arrow && --depth === 0) return index + 1
  }
  return text.length
}

/**
 * Whether a library's source file, by its path within the library's sources, is in its options module: the module named
 * `options` (`options.<extension>`, or anything in a directory `options/`), at any depth.
 */
export const optionsModule = (path, extension) => new RegExp(`(?:^|/)options(?:\\.${extension}$|/)`, 'u').test(path)
