import assert from 'node:assert/strict'
import test from 'node:test'
import {Type} from 'typebox'
import {OptionsError, parseOptions} from '../src/extractor/options.ts'

const Options = Type.Object(
  {
    file: Type.String({default: 'flags.json', minLength: 1}),
    owners: Type.Optional(Type.Array(Type.String())),
    style: Type.Optional(Type.Union([Type.Literal('short'), Type.Literal('long')])),
  },
  {additionalProperties: false},
)

test('options fill in their defaults and keep what the definition gives', () => {
  const options: {file: string; owners?: string[]} = parseOptions(Options, {owners: ['web']})
  assert.deepEqual(options, {file: 'flags.json', owners: ['web']})
  assert.deepEqual(parseOptions(Options, undefined), {file: 'flags.json'})
  assert.match(JSON.stringify(Options), /"file":\{"type":"string","default":"flags\.json"/u)
})

test('options name each problem where the definition writes it', () => {
  assert.throws(
    () => parseOptions(Options, {file: '', owners: ['web', 3], style: 'wide', colour: 'red'}),
    (error: unknown) => {
      assert.ok(error instanceof OptionsError)
      assert.deepEqual(error.problems.map(problem => `${problem.path} ${problem.message}`).toSorted(), [
        "inputs.colour isn't an option of this extractor",
        'inputs.file must not have fewer than 1 characters',
        'inputs.owners[1] must be string',
        'inputs.style must be one of "short", "long"',
      ])
      return true
    },
  )
})

test('a property the schema forbids outright is a problem, not an unknown option', () => {
  const forbidding = {type: 'object', properties: {retired: false}}
  assert.throws(() => void Reflect.apply(parseOptions, undefined, [forbidding, {retired: true}]), OptionsError)
})
