// The pull request comment's own words (decision 0222): the Action's catalogs in messages/ (`<locale>.json`, MessageFormat
// 2 sources by message ID), each message taken from the first locale of the comment's chain that has it and formatted
// in that locale by the renderer SDK's formatter, bundled dependency-free (words.generated.mjs). No dependencies.
import {readdirSync, readFileSync} from 'node:fs'
import {formatMessage, localeChain, messageResolver} from './words.generated.mjs'

/** Where the Action's catalogs are, one `<locale>.json` each. */
const messages = new URL('../messages/', import.meta.url)

/** The Action's catalogs, by locale: every `<locale>.json` in messages/. */
export const actionCatalogs = Object.fromEntries(
  readdirSync(messages)
    .filter(name => name.endsWith('.json'))
    .map(name => [name.slice(0, -'.json'.length), JSON.parse(readFileSync(new URL(name, messages), 'utf8'))]),
)

/**
 * The comment's words in `locale` (English when it's undefined): `say(id, args)` formats message `id` from the first
 * locale of its chain (the tag, each shorter tag, then English) whose catalog has it, in that locale, with `args`.
 * Arguments are text as the comment shows it (escaped already) or numbers; no directional isolates are added, and inline
 * `{#code}` says its text as a Markdown code span. An ID English lacks is a mistake in the Action, so `say` throws.
 * @param {string | undefined} locale
 * @param {Record<string, Record<string, string>>} [catalogs] The catalogs by locale; the Action's own by default.
 * @returns {(id: string, args?: Record<string, unknown>) => string}
 */
export function commentWords(locale, catalogs = actionCatalogs) {
  const english = catalogs.en ?? {}
  const resolve = messageResolver(localeChain(locale), [catalogs])
  return (id, args = {}) => {
    const found = Object.hasOwn(english, id) ? resolve(id) : undefined
    if (!found) throw new Error(`The Action's English catalog has no message ${id}`)
    return formatMessage(found.source, found.locale, args, {isolate: false, code: 'prose'})
  }
}
