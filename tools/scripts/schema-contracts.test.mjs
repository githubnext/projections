import {test} from 'node:test'
import assert from 'node:assert/strict'
import {Linter} from 'eslint'
import tseslint from 'typescript-eslint'
import {schemaContracts, schemaTypeNames} from './schema-contracts.mjs'

const linter = new Linter({configType: 'flat'})
const flagged = code =>
  linter.verify(
    code,
    {files: ['**/*.ts'], languageOptions: {parser: tseslint.parser}, rules: {'no-restricted-syntax': ['error', ...schemaContracts()]}},
    'source.ts',
  ).length

test("the schema-owned names are the schemas package's exported types, the runner API's included", () => {
  const names = schemaTypeNames()
  for (const name of [
    'Definition',
    'InvalidDefinition',
    'CheckStep',
    'Sweep',
    'SweepCell',
    'OnboardingWrite',
    'WorkspaceChanges',
    'Pairs',
  ]) {
    assert.ok(names.includes(name), name)
  }
  assert.ok(!names.includes('RevisionPair'))
})

test('declaring a type the schemas own again, or casting to one, is flagged', () => {
  for (const code of [
    'export interface WorkspaceChanges { generation: number; changes: string[]; complete: boolean }',
    'interface Sweep { id: string }',
    'export type OnboardingFile = {path: string}',
    'const write = value as Partial<OnboardingWrite> | null',
    'const sweep = (response.body as {sweep?: Sweep | null} | null)?.sweep',
    'const steps = report as {projections?: {steps?: CheckStep[]}[]}',
    'const definition = item as unknown as Definition',
  ]) {
    assert.ok(flagged(code) > 0, code)
  }
})

test('importing, re-exporting, deriving from and decoding them is not', () => {
  for (const code of [
    "import type {Sweep} from '@githubnext/projections-schemas/runner'",
    "export type {OnboardingFile, OnboardingWrite} from '@githubnext/projections-schemas/runner'",
    "export type RevisionPair = Pick<Pair, 'before' | 'after'>",
    'const recent: {sweep?: Sweep} = {}',
    "const {sweep} = decodeRunnerResponse('sweep', response.body)",
    'const message = data as Partial<HostMessage> | null',
    'interface RunnerReply { status: number }',
  ]) {
    assert.equal(flagged(code), 0, code)
  }
})
