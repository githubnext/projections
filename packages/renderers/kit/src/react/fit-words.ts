// A status line's words fitted to its room, cut short at its end.

/**
 * The words of a status line no wider than `room`: whole when they fit, else the last cut short with an ellipsis (then
 * the one before it), and a part that can't keep a character left out. `line` is a line's width with these words.
 */
export function fitWords(words: readonly string[], room: number | undefined, line: (words: readonly string[]) => number): string[] {
  if (room === undefined || line(words) <= room) return [...words]
  const fitted = [...words]
  while (fitted.length > 1 || (fitted.length === 1 && fitted[0] !== '')) {
    const index = fitted.length - 1
    const word = words[index] ?? ''
    const characters = Array.from(word)
    let low = 0
    let high = characters.length
    while (high - low > 1) {
      const keep = Math.floor((low + high) / 2)
      fitted[index] = `${characters.slice(0, keep).join('').trimEnd()}…`
      if (line(fitted) <= room) low = keep
      else high = keep
    }
    if (low) {
      fitted[index] = `${characters.slice(0, low).join('').trimEnd()}…`
      return fitted
    }
    if (fitted.length === 1) fitted[0] = ''
    else fitted.pop()
  }
  return fitted
}
