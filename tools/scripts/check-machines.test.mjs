import assert from 'node:assert/strict'
import {join, resolve} from 'node:path'
import {test} from 'node:test'
import {RuleTester} from 'eslint'
import {exploredMachines} from './check-machines/explored.mjs'
import {lifecycleRule} from './check-machines/lifecycle-rule.mjs'

RuleTester.describe = (_name, run) => run()
RuleTester.it = (name, run) => test(name, run)
RuleTester.itOnly = RuleTester.it
const tester = new RuleTester({languageOptions: {ecmaVersion: 'latest', sourceType: 'module'}})

tester.run('machines/lifecycle', lifecycleRule, {
  valid: [
    // A ref holding something other than a flag, a timer outside an effect, and a setter called directly.
    'const element = useRef(null); const id = setTimeout(tick, 10)',
    'const [value, setValue] = useState(0); useEffect(() => { setValue(1) })',
    // A machine's send from a deferred callback is how results reach it.
    'const [state, send] = useMachine(machine, options); useEffect(() => { load().then(result => send({type: "loaded", result})) })',
    // A function called from a promise callback that isn't a useState setter, even one named like a setter elsewhere.
    'load().then(result => record(result))',
    'function A() { const [v, setValue] = useState(0) } function B(setValue) { load().then(() => setValue(1)) }',
  ],
  invalid: [
    {code: 'const pressed = useRef(false)', errors: [{messageId: 'booleanRef'}]},
    {code: 'useLayoutEffect(() => { const frame = requestAnimationFrame(measure) })', errors: [{messageId: 'timerInEffect'}]},
    {code: 'React.useEffect(() => { window.setTimeout(() => undefined, 0) })', errors: [{messageId: 'timerInEffect'}]},
    {
      code: 'const [rows, setRows] = useState([]); useEffect(() => { fetchRows().then(rows => setRows(rows)) })',
      errors: [{messageId: 'deferredSetState', data: {setter: 'setRows', callback: 'then'}}],
    },
    {
      code: 'function Copy() { const [copied, setCopied] = useState(false); return () => setTimeout(() => setCopied(false), 1000) }',
      errors: [{messageId: 'deferredSetState', data: {setter: 'setCopied', callback: 'setTimeout'}}],
    },
  ],
})

test('a machine is explored only by an imported explore, given the imported machine, in code a test case runs', () => {
  const workspace = resolve('/repo/packages/host')
  const files = new Map([
    [join(workspace, 'tsconfig.json'), '{\n  // Compiled to dist/ui.\n  "compilerOptions": {"outDir": "dist/ui", "rootDir": "src"}\n}\n'],
    [join(workspace, 'src/lifecycle.ts'), 'export const pageLifecycle = defineMachine<State, Event>()({})\n'],
    [join(workspace, 'src/other.ts'), 'export const pageLifecycle = {}\n'],
    [join(workspace, 'src/index.ts'), "export {pageLifecycle as lifecycle} from './lifecycle.js'\nexport * from './other-index.js'\n"],
    // An explicit export takes precedence over a star export of the same name.
    [join(workspace, 'src/barrel.ts'), "export * from './other.js'\nexport {pageLifecycle} from './lifecycle.js'\n"],
  ])
  const machine = `${join(workspace, 'src/lifecycle.ts')}#pageLifecycle`
  const explored = text => {
    const path = join(workspace, 'test/page.test.mjs')
    const read = file => files.get(file)
    return exploredMachines(workspace, new Map([[path, `import {test} from 'node:test'\n${text}`]]), read).has(machine)
  }
  const testing = "import {explore} from '@githubnext/projections-machine/testing'\n"
  const built = "import {pageLifecycle} from '../dist/ui/lifecycle.js'\n"
  for (const passing of [
    `${testing}${built}test('explores', () => { explore(pageLifecycle, {}) })\n`,
    "import {explore as walk} from '@githubnext/projections-machine/testing'\nimport {pageLifecycle as machine} from '../src/lifecycle.ts'\ntest('explores', () => walk(machine, {}))\n",
    "import * as testing from '@githubnext/projections-machine/testing'\nimport * as host from '../dist/ui/index.js'\ntest('explores', () => testing.explore(host.lifecycle, {}))\n",
    `${testing}${built}const walk = () => explore(pageLifecycle, {})\ntest('explores', () => { walk() })\n`,
    `${testing}${built}import {describe} from 'node:test'\ndescribe('the page', () => { test('explores', () => explore(pageLifecycle, {})) })\n`,
    `${testing}import {pageLifecycle} from '../dist/ui/barrel.js'\ntest('explores', () => explore(pageLifecycle, {}))\n`,
  ]) {
    assert.equal(explored(passing), true, passing)
  }
  for (const failing of [
    `${testing}${built}test('explores', () => {})\n// explore(pageLifecycle, {})\n`,
    `${testing}${built}test('explores', () => 'explore(pageLifecycle, {})')\n`,
    `${built}const explore = () => undefined\ntest('explores', () => explore(pageLifecycle, {}))\n`,
    `${testing}import {pageLifecycle} from '../src/other.ts'\ntest('explores', () => explore(pageLifecycle, {}))\n`,
    `${testing}${built}test('explores', () => { const pageLifecycle = {}; explore(pageLifecycle, {}) })\n`,
    `${testing}${built}explore(pageLifecycle, {})\nfunction walk() { explore(pageLifecycle, {}) }\ntest('explores', () => {})\n`,
    `${testing}${built}test.skip('explores', () => explore(pageLifecycle, {}))\n`,
    `${testing}${built}test('explores', {skip: true}, () => explore(pageLifecycle, {}))\n`,
    `${testing}${built}import {describe} from 'node:test'\ndescribe('the page', () => { explore(pageLifecycle, {}) })\n`,
    `${testing}${built}const result = explore(pageLifecycle, {})\ntest('explores', () => result)\n`,
  ]) {
    assert.equal(explored(failing), false, failing)
  }
})
