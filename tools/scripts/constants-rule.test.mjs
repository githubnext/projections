import assert from 'node:assert/strict'
import {test} from 'node:test'
import {RuleTester} from 'eslint'
import tseslint from 'typescript-eslint'
import {constantsPlugin, isConstantsFile} from './constants-rule.mjs'

RuleTester.describe = (_name, run) => run()
RuleTester.it = (name, run) => test(name, run)
RuleTester.itOnly = RuleTester.it
const tester = new RuleTester({languageOptions: {parser: tseslint.parser}})
const bare = number => ({messageId: 'bare', data: {number}})

tester.run('constants/no-bare-numbers', constantsPlugin.rules['no-bare-numbers'], {
  valid: [
    // Empty, one, not found, halving and doubling.
    'const empty = items.length === 0; const last = items.length - 1; const missing = -1; const half = width / 2',
    // An index into an array or tuple.
    'const [first, second] = [pair[0], pair[3]]',
    // Numbers in types.
    'type Version = {version: 1 | 4}; type Third = Tuple[3]; type Negative = -5',
    // Numeric keys of a type's members are names.
    'type Responses = {200: string; 404?: string}; interface Handlers {500(): void}',
    // Anything in a constants file, by name or under a constants/ directory.
    {code: '/** The gap between rows, in pixels. */ export const rowGap = 12', filename: 'src/constants.ts'},
    {code: 'export const limits = {rows: 500}', filename: 'packages/kit/src/constants/table.ts'},
  ],
  invalid: [
    {code: 'const width = height * 16', errors: [bare('16')]},
    // A number named in place still belongs in the constants file.
    {code: 'const rowGap = 12', errors: [bare('12')]},
    {code: 'setTimeout(tick, 1_000)', errors: [bare('1_000')]},
    {code: 'const offset = -8', errors: [bare('-8')]},
    {code: 'const opacity = 0.5', errors: [bare('0.5')]},
    {code: 'const big = 10n', errors: [bare('10n')]},
    // A numeric key of an object value is a value's key, and its value is still a number.
    {code: 'const sizes = {3: 12}', errors: [bare('3'), bare('12')]},
    // A fractional index isn't an index.
    {code: 'const value = row[1.5]', errors: [bare('1.5')]},
    // A negative index isn't an element index.
    {code: 'const value = items[-8]', errors: [bare('-8')]},
    // A file merely mentioning constants isn't a constants file.
    {code: 'const size = 3', filename: 'src/constants-table.ts', errors: [bare('3')]},
  ],
})

test('a constants file is recognised by its path inside the checkout', () => {
  const checkout = '/tmp/constants/projections'
  assert.equal(isConstantsFile(`${checkout}/src/view.ts`, checkout), false)
  assert.equal(isConstantsFile(`${checkout}/src/constants.ts`, checkout), true)
  assert.equal(isConstantsFile(`${checkout}/src/constants/table.ts`, checkout), true)
})

// With type information, only an object with a numeric length (array, tuple, string) takes an index.
const typed = new RuleTester({
  languageOptions: {
    parser: tseslint.parser,
    parserOptions: {projectService: {allowDefaultProject: ['*.ts']}, tsconfigRootDir: import.meta.dirname},
  },
})
typed.run('constants/no-bare-numbers with types', constantsPlugin.rules['no-bare-numbers'], {
  valid: [
    {code: 'declare const items: string[]; export const third = items[3]', filename: 'indexes.ts'},
    {code: 'declare const pair: [number, number, number?, number?]; export const last = pair[3]', filename: 'indexes.ts'},
    {code: "export const letter = 'abcdef'[4]", filename: 'indexes.ts'},
    {code: 'declare const bytes: Uint8Array | undefined; export const byte = bytes?.[5]', filename: 'indexes.ts'},
  ],
  invalid: [
    {code: 'declare const timeouts: Record<number, number>; export const t = timeouts[500]', filename: 'indexes.ts', errors: [bare('500')]},
    {code: 'declare const statuses: {404: string}; export const s = statuses[404]', filename: 'indexes.ts', errors: [bare('404')]},
  ],
})
