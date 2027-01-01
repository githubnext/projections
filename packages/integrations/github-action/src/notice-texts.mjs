/**
 * The notices `value` (a comparison, or a result of the CLI's batch) records, in English: its entries' messages
 * (`noticeEntries`), else, from a CLI that wrote none, its `notices`. The Action shows them in English.
 */
export function noticeTexts(value) {
  const entries = value?.noticeEntries
  if (Array.isArray(entries)) return entries.map(entry => entry?.message)
  else return Array.isArray(value?.notices) ? value.notices : []
}
