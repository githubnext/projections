// The sticky comment's lines that say what happened, in its words (`say`, words.mjs): each shown projection's result,
// each other projection's in the table, and the footer naming the commits and runs it compared. No dependencies.
import {markdownCode, markdownText} from '../lib.mjs'

/** The most characters of the CLI version the comment names. */
const maxVersionText = 100
/** The characters of a commit SHA the comment shows. */
const shortSha = 7

/** Why a projection failed or couldn't be compared, as its result says it: its message, or where to look. */
function failure(projection, say) {
  return {message: markdownText(projection.message ?? say('action.see-workflow-run'))}
}

/**
 * What one projection's heading says happened to it: the message, and its arguments. A changed projection says how many
 * items it adds, removes and modifies.
 */
const resultLines = {
  changed: ({counts}) => [
    'action.result-changed',
    {added: counts?.added ?? 0, removed: counts?.removed ?? 0, modified: counts?.modified ?? 0},
  ],
  unchanged: () => ['action.result-unchanged'],
  added: () => ['action.result-added'],
  removed: () => ['action.result-removed'],
  redefined: () => ['action.result-redefined'],
  failed: (projection, say) => ['action.result-failed', failure(projection, say)],
  error: (projection, say) => ['action.result-error', failure(projection, say)],
}

/** What one projection's heading says happened to it; nothing for a status it has no line for. */
export function resultLine(projection, say) {
  const line = resultLines[projection.status]
  if (!line) return ''
  const [id, args] = line(projection, say)
  return say(id, args)
}

/** The message with which the table of projections the comment doesn't show describes each. */
const tableResults = {
  changed: 'action.table-changed',
  unchanged: 'action.table-unchanged',
  added: 'action.table-added',
  removed: 'action.table-removed',
  redefined: 'action.table-redefined',
  failed: 'action.table-failed',
  'not-produced': 'action.table-not-produced',
  unavailable: 'action.table-unavailable',
  error: 'action.table-error',
  'custom-comparator': 'action.table-custom-comparator',
  withheld: 'action.table-withheld',
  absent: 'action.table-absent',
}

/** How the table of projections the comment doesn't show describes one (its status is one checkIndex takes). */
export function tableResult(projection, say) {
  return say(tableResults[projection.status])
}

/** A commit as the comment shows it: its first characters, as code. */
const shortCommit = sha => markdownCode(String(sha).slice(0, shortSha))

/**
 * The footer's sentence: the base commit compared with the head's merge commit, each linked with its run, and the CLI
 * and the comparison's run (`runUrl`). In a stack, the pull request below's run projected the base commit's files: its
 * merge commit has the same tree.
 * @param {any} index The compare command's index (checkIndex).
 * @param {{server: string, runUrl?: string}} links
 * @param {(id: string, args?: Record<string, unknown>) => string} say
 */
export function comparedLine(index, {server, runUrl}, say) {
  const commit = sha => `[${shortCommit(sha)}](${server}/${index.repository}/commit/${sha})`
  const run = id => (id ? say('action.run-link', {url: `${server}/${index.repository}/actions/runs/${id}`}) : '')
  const stacked = index.base.stacked && index.base.run
  const version = markdownText(String(index.cli ?? '').slice(0, maxVersionText))
  return say('action.compared', {
    base: commit(index.base.revision),
    baseRun: run(index.base.run),
    // One sentence in each variant: whether it was a stack and names the CLI select it, not clauses pieced together.
    inStack: stacked ? 'yes' : 'no',
    stacked: stacked ? String(index.base.stacked) : '',
    head: commit(index.head.revision),
    headRun: run(index.head.run),
    headCommit: shortCommit(index.head.head),
    withCli: index.cli ? 'yes' : 'no',
    version,
    comparisonRun: runUrl ? say('action.comparison-run', {url: runUrl}) : '',
  })
}
