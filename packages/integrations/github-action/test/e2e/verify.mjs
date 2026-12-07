// Checks what the Action produced for fixture.mjs's pull request: both projections of the merge commit extracted as the
// pull request leaves them, the one whose build outputs nothing produced reported as not produced (which
// fail-on-error doesn't count), and, when snapshots were rendered, a light and a dark PNG of the one asked for.
//
//   node packages/integrations/github-action/test/e2e/verify.mjs MANIFEST [SNAPSHOTS_DIRECTORY]
import assert from 'node:assert/strict'
import {readFileSync, readdirSync} from 'node:fs'
import path from 'node:path'

const [manifestPath, snapshots] = process.argv.slice(2)
if (!manifestPath) throw new Error('Usage: verify.mjs MANIFEST [SNAPSHOTS_DIRECTORY]')
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'))
assert.equal(manifest.subject.kind, 'pull-request')
assert.match(manifest.subject.revision ?? '', /^[0-9a-f]{40}$/u, 'the merge commit is the projected revision')
assert.deepEqual(
  manifest.projections.map(({id, status}) => ({id, status})),
  [
    {id: 'services', status: 'extracted'},
    {id: 'tables', status: 'not-produced'},
    {id: 'teams', status: 'extracted'},
  ],
  JSON.stringify(manifest.projections),
)
assert.equal(manifest.projections[1].diagnostics[0].code, 'BUILD_OUTPUTS_UNAVAILABLE')
const document = id => readFileSync(path.join(path.dirname(manifestPath), 'projections', `${id}.json`), 'utf8')
const extraction = id => JSON.parse(document(id))
for (const id of ['services', 'teams']) assert.equal(extraction(id).provenance.revision.commit, manifest.subject.revision, id)
assert.match(document('teams'), /team:zeta/u, 'the Python extractor saw the added team')
assert.doesNotMatch(document('services'), /service:payments/u, 'the Node extractor saw the retired service gone')
assert.match(document('services'), /service:orders/u)
if (snapshots) {
  const images = readdirSync(snapshots).filter(file => file.endsWith('.png'))
  assert.deepEqual(images.toSorted(), ['teams.dark.png', 'teams.light.png'])
}
console.log(`The Action projected ${manifest.projections.length} projections${snapshots ? ' and rendered their snapshots' : ''}`)
