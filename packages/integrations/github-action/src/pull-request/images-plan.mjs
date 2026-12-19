// The images step's plan (.github/workflows/pull-request-images.yml): which of this workflow run's comparisons have
// images to publish, each with its pull request, so each publishes and comments in the pull request's comment queue.
// Reads the comparison artifacts the pull request workflow uploaded in this run, each named after the pull request run
// it compared (projections-comparison-<run ID>), downloaded into PROJECTIONS_COMPARISONS (see downloaded).
import {appendFileSync, existsSync, readFileSync, readdirSync} from 'node:fs'
import path from 'node:path'
import {checkIndex} from './comment.mjs'
import {comparisonIndex, notable} from './lib.mjs'

const environment = process.env
const directory = environment.PROJECTIONS_COMPARISONS ?? ''
const repository = environment.GITHUB_REPOSITORY ?? ''

/** A comparison artifact's name, with the pull request run it compared. */
const artifactName = /^projections-comparison-(\d{1,20})$/u

/**
 * The comparisons downloaded, each with the run its artifact is named after: actions/download-artifact extracts each
 * artifact the pattern matches into a directory of its own, named after it, except when it matches exactly one, which
 * it extracts into the download directory itself, its name unknown here (the pattern matched only comparison
 * artifacts, and the images job downloads it by the run it compared).
 */
function downloaded() {
  if (!existsSync(directory)) return []
  const single = path.join(directory, comparisonIndex)
  if (existsSync(single)) return [{name: 'The comparison artifact', file: single}]
  return readdirSync(directory)
    .toSorted()
    .flatMap(name => {
      const [, run] = artifactName.exec(name) ?? []
      const file = path.join(directory, name, comparisonIndex)
      // A run the compare command skipped uploaded no comparison.
      return run && existsSync(file) ? [{name, file, run}] : []
    })
}

const comparisons = []
for (const {name, file, run} of downloaded()) {
  const index = checkIndex(JSON.parse(readFileSync(file, 'utf8')))
  if (index.repository !== repository) throw new Error(`${name} is ${index.repository}'s comparison, not ${repository}'s`)
  const compared = String(index.head.run)
  if (run !== undefined && compared !== run) throw new Error(`${name} compares run ${compared}, not run ${run}`)
  if (!/^\d{1,20}$/u.test(compared)) throw new Error(`${name} compares no run: ${compared}`)
  // The comment shows only notable projections, and images only of those that have them.
  const drawn = index.projections.some(projection => projection.notable && projection.images?.length)
  if (notable(index) && drawn) comparisons.push({run: Number(compared), number: index.number})
}
console.log(
  comparisons.length
    ? `Images to publish: ${comparisons.map(({run, number}) => `run ${run} (pull request #${number})`).join(', ')}.`
    : 'No comparison in this run has images to publish.',
)
if (environment.GITHUB_OUTPUT) appendFileSync(environment.GITHUB_OUTPUT, `comparisons=${JSON.stringify(comparisons)}\n`)
