// Runs the Projections CLI for this workflow's pull_request or push event and
// writes the artifact directory: one document per projection and the manifest.
//
// It projects only the commit the job checked out (GITHUB_SHA: on a pull
// request, GitHub's merge commit), in place, so extractors read what the job
// installed and built. It runs no Git command and looks up no other run: what
// it produces depends only on that commit. Comparing is for consumers of the
// artifact, such as `projections compare --ci`.
import {spawnSync} from 'node:child_process'
import {appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync} from 'node:fs'
import path from 'node:path'
import {artifactManifest, cliArguments, eventSubject, repositoryRoot, splitBatch} from './lib.mjs'
import {failedVerifications, verificationAnnotations} from './verification.mjs'

const environment = process.env
const output = (name, value) => {
  if (environment.GITHUB_OUTPUT) appendFileSync(environment.GITHUB_OUTPUT, `${name}=${value}\n`)
}
const repo = path.resolve(environment.INPUT_WORKING_DIRECTORY || '.')
const temporary = environment.RUNNER_TEMP
const cli = environment.PROJECTIONS_CLI
if (!temporary || !cli) throw new Error('RUNNER_TEMP and PROJECTIONS_CLI must be set')

// Testing the Action itself: another event for a repository other than the workflow's.
const test = environment.PROJECTIONS_TEST_EVENT_PATH
const event = JSON.parse(readFileSync(test || environment.GITHUB_EVENT_PATH, 'utf8'))
const subject = eventSubject(
  test ? environment.PROJECTIONS_TEST_EVENT_NAME : environment.GITHUB_EVENT_NAME,
  event,
  test ? environment.PROJECTIONS_TEST_REF : environment.GITHUB_REF,
  {sha: test ? environment.PROJECTIONS_TEST_SHA : environment.GITHUB_SHA},
)

const trust = environment.INPUT_TRUST === 'true'
const work = path.join(temporary, 'projections-run')
rmSync(work, {recursive: true, force: true})
mkdirSync(work, {recursive: true})
const batchPath = path.join(work, 'batch.json')
const args = ['-C', repo, ...cliArguments(subject, {trust, output: batchPath})]
console.log(`projections ${args.join(' ')}`)
const result = spawnSync(cli, args, {cwd: repo, stdio: 'inherit'})
if (result.error) throw result.error
// The CLI writes the complete batch, then exits unsuccessfully if any projection failed.
if (!existsSync(batchPath)) throw new Error(`The Projections CLI failed with exit status ${result.status} before producing a result`)

const [owner, name] = (environment.GITHUB_REPOSITORY ?? '').split('/')
const version = spawnSync(cli, ['--version'], {encoding: 'utf8'}).stdout?.trim() || 'unknown'
const {manifest, files} = splitBatch(JSON.parse(readFileSync(batchPath, 'utf8')), {
  subject,
  trust,
  cli: version,
  action: environment.ACTION_REPOSITORY ? `${environment.ACTION_REPOSITORY}@${environment.ACTION_REF}` : undefined,
  repository: {id: Number(environment.GITHUB_REPOSITORY_ID), owner, name},
  run: {id: Number(environment.GITHUB_RUN_ID), attempt: Number(environment.GITHUB_RUN_ATTEMPT)},
})
const directory = path.join(temporary, 'projections-artifact')
rmSync(directory, {recursive: true, force: true})
for (const [file, bytes] of files) {
  mkdirSync(path.dirname(path.join(directory, file)), {recursive: true})
  writeFileSync(path.join(directory, file), bytes)
}
const annotate = (level, projection) => {
  for (const diagnostic of projection.diagnostics) {
    console.log(`::${level} title=Projection ${projection.id}::${diagnostic.code}: ${diagnostic.message.replaceAll(/\r?\n/gu, ' ')}`)
  }
}
const failed = manifest.projections.filter(projection => projection.status === 'error')
for (const projection of failed) annotate('error', projection)
// Its build outputs weren't produced by this job (a step that was skipped, say): reported, never a failure.
const unproduced = manifest.projections.filter(projection => projection.status === 'not-produced')
for (const projection of unproduced) annotate('warning', projection)
// Structural verification: what enforcing each projection's rules found, reported apart from extraction failures.
const verifications = new Map()
for (const projection of manifest.projections) {
  if (projection.verification?.path) {
    verifications.set(projection.id, JSON.parse(readFileSync(path.join(directory, projection.verification.path), 'utf8')))
  }
}
// A failing rule's violations are annotated on the code its extraction's evidence cites, so they show in the diff.
const extractions = new Map()
for (const projection of manifest.projections) {
  if (projection.path && verifications.has(projection.id) && verifications.get(projection.id).enforcement !== 'pass') {
    extractions.set(projection.id, JSON.parse(readFileSync(path.join(directory, projection.path), 'utf8')))
  }
}
// Evidence paths are relative to the repository the job checked out (an annotation's path is too), so whether one
// names a file is asked of that repository's root: the nearest directory holding `.git` at or above the working
// directory, which may be a project inside it or a checkout outside the workspace's root.
const repository = repositoryRoot(repo)
const isFile = file => statSync(path.join(repository, ...file.split('/')), {throwIfNoEntry: false})?.isFile() === true
for (const line of verificationAnnotations(manifest, verifications, {extractions, isFile})) console.log(line)
output('directory', directory)
output('verification-failed', failedVerifications(manifest))
output('manifest', path.join(directory, artifactManifest))
output('projections', manifest.projections.length)
output('failed', failed.length)
output('not-produced', unproduced.length)
output('pull-request', subject.kind === 'pull-request' ? subject.number : '')
