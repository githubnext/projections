// Cutting a diagnostic the CLI shared to fit: an extraction's failure is its envelope, its summary followed by its
// first error's location and code and where the whole error is. A cut that kept only the start would drop those, so a
// shortened message keeps that suffix whole when it can and cuts the summary before it. The CLI's `shortened`
// (packages/cli/src/runtime/shared.rs) cuts the same way.

/** How many characters of a message's start `shortened` keeps when it has no envelope suffix to keep whole. */
export const shortenedStart = 100
/** The fewest characters of an envelope's summary kept before its suffix; a longer suffix is cut from its start. */
export const shortenedMinSummary = 40
/**
 * What starts an envelope's suffix: its first error, what a process that reported no failure says instead, or, without
 * either, the sentence saying where the whole error is.
 */
const suffixStarts = [' First: ', " It didn't report why.", ' The whole error is in ']

/**
 * How many characters an envelope's suffix in `message` has, when it has one: from the earliest of `suffixStarts`, each
 * its last occurrence, with the stop that ends the summary before it.
 * @param {string} message
 */
function envelopeSuffix(message) {
  const found = suffixStarts.map(start => message.lastIndexOf(start)).filter(at => at >= 0)
  if (!found.length) return undefined
  const at = Math.min(...found)
  const start = /[.!?:]$/u.test(message.slice(0, at)) ? at - 1 : at
  return [...message.slice(start)].length
}

/**
 * The characters of `message`'s start `shortened` keeps when it cuts it to `length`: all the envelope suffix leaves, at
 * least `shortenedMinSummary`, or `shortenedStart` for a message without one.
 * @param {string} message
 * @param {number} length
 */
function keptStart(message, length) {
  const suffix = envelopeSuffix(message)
  if (suffix === undefined) return shortenedStart
  if (suffix + 1 + shortenedMinSummary <= length) return length - suffix - 1
  return shortenedMinSummary
}

/**
 * `message` in at most `length` characters: whole when it fits, else its start and its end around an ellipsis, the end
 * an envelope's whole suffix when it leaves room for `shortenedMinSummary` of its summary.
 * @param {string} message
 * @param {number} length
 */
export function shortened(message, length) {
  const characters = [...message]
  if (characters.length <= length) return message
  const start = Math.min(keptStart(message, length), length - 1)
  const end = length - start - 1
  const tail = end > 0 ? characters.slice(-end).join('') : ''
  return `${characters.slice(0, start).join('')}…${tail}`
}
