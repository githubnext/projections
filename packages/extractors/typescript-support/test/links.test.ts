import assert from 'node:assert/strict'
import {mkdir, mkdtemp, realpath, rm, symlink, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {test, type TestContext} from 'node:test'
import {resolveInstalled} from '../src/typescript/links.ts'

/** A new directory holding `files`, removed after the test. */
async function directory(t: TestContext, files: Record<string, string>): Promise<string> {
  const root = await realpath(await mkdtemp(path.join(tmpdir(), 'links-')))
  t.after(() => rm(root, {recursive: true, force: true}))
  for (const [file, text] of Object.entries(files)) {
    await mkdir(path.dirname(path.join(root, file)), {recursive: true})
    await writeFile(path.join(root, file), text)
  }
  return root
}

test(
  'a backslash in a link target is part of a name outside Windows, not a separator',
  {skip: process.platform === 'win32' && 'a backslash separates names on Windows'},
  async t => {
    const root = await directory(t, {'node_modules/store\\pkg/index.d.ts': '', 'node_modules/store/pkg/index.d.ts': ''})
    await symlink('store\\pkg', path.join(root, 'node_modules/pkg'), 'dir')
    assert.deepEqual(await resolveInstalled(root, 'node_modules/pkg/index.d.ts'), {
      installed: path.join(root, 'node_modules', 'store\\pkg', 'index.d.ts'),
      offset: 'node_modules/store\\pkg/index.d.ts',
    })
  },
)
