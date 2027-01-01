// What an exported page's script (`export/page.js`) leaves out: it presents only the document the CLI wrote into it,
// so it carries none of the views it never opens, the runner's client or the JSON Schemas' validators. Each is told by
// a string only it holds, which the mountable bundle (`mount.js`) still carries.
import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import {test} from 'node:test'

const built = name => readFile(new URL(`../dist/client/${name}`, import.meta.url), 'utf8')

const left = {
  "the JSON Schemas' validators (loadArtifact)": 'Invalid artifact envelope',
  "the runner's client": "The local runner's response to",
  'the snapshot view': 'The snapshot page needs a document',
  'the Explore view': 'Paste it into your coding agent',
  "the fixtures' renderer checks": 'Every change shown in diff mode',
}

test('the export page carries nothing it never runs', async () => {
  const [page, mount] = await Promise.all([built('export/page.js'), built('mount.js')])
  for (const [what, marker] of Object.entries(left)) {
    assert.ok(mount.includes(marker), `mount.js should carry ${what}`)
    assert.ok(!page.includes(marker), `the export page carries ${what}`)
  }
})
