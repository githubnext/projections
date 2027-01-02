// The Action's commands, each an action.yml, in GitHub's pattern for a repository of several actions: the project
// command at the repository root (`githubnext/projections@v0`) and each other command in a directory of its own
// (`githubnext/projections/publish@v0`, `compare`, `comment` and `artifact`). Each declares only its own inputs: an input none of its steps reads belongs
// to another command, or to none. The project command's inputs that belonged to another command are removed, and a
// workflow that still sets one fails, naming the command that replaces it.
import test from 'node:test'
import assert from 'node:assert/strict'
import {existsSync, readFileSync, readdirSync} from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {parse} from 'yaml'
import {removedInputs} from '../src/removed.mjs'

const root = fileURLToPath(new URL('../../../../', import.meta.url))
const read = file => parse(readFileSync(path.join(root, file), 'utf8'))

/** Each command's action.yml: the root's, and every top-level directory's. */
const commands = Object.fromEntries([
  ['project', 'action.yml'],
  ...readdirSync(root, {withFileTypes: true})
    .filter(entry => entry.isDirectory() && !entry.name.startsWith('.') && existsSync(path.join(root, entry.name, 'action.yml')))
    .map(entry => [entry.name, `${entry.name}/action.yml`]),
])

/** The inputs a value (a step, or the outputs) reads through `inputs.<name>` expressions. */
function readInputs(value) {
  return new Set([...JSON.stringify(value).matchAll(/\binputs\.([\w-]+)/gu)].map(match => match[1]))
}

test('the commands are project, publish, compare, comment and artifact', () => {
  assert.deepEqual(Object.keys(commands).toSorted(), ['artifact', 'comment', 'compare', 'project', 'publish'])
})

/** The project command's step that fails on a removed input, the one step that reads inputs no command declares. */
const removedInputsStep = step => step.id === 'removed-inputs'

test('each action.yml declares only its own inputs: every input it declares, its steps read, and no other', () => {
  for (const [command, file] of Object.entries(commands)) {
    const action = read(file)
    const declared = Object.keys(action.inputs ?? {})
    const used = readInputs([action.runs.steps.filter(step => !removedInputsStep(step)), action.outputs])
    assert.deepEqual(
      declared.filter(input => !used.has(input)),
      [],
      `${file} declares inputs none of its steps read: they belong to another command, or to none`,
    )
    assert.deepEqual(
      [...used].filter(input => !declared.includes(input)),
      [],
      `${file}'s steps read inputs it doesn't declare`,
    )
    for (const [name, input] of Object.entries(action.inputs ?? {})) {
      assert.equal(typeof input.description, 'string', `${command}'s ${name} has no description`)
      assert.notEqual(input.default, undefined, `${command}'s ${name} has no default: every input is optional`)
    }
  }
})

test("the project command's removed inputs are undeclared, its first step fails on each, and each names its replacement", () => {
  const action = read(commands.project)
  for (const entry of removedInputs) {
    assert.equal(action.inputs[entry.input], undefined, `${entry.input} is removed, but action.yml still declares it`)
    assert.ok(commands[entry.command], `${entry.input} names ${entry.command}, which is no command`)
    if (entry.replacement) {
      assert.ok(read(commands[entry.command]).inputs[entry.replacement], `${entry.command} has no ${entry.replacement} input`)
    }
  }
  // It runs first, so nothing is installed or projected for a workflow that still sets one; it is told each one, and
  // the artifact-name its replacement downloads, and reads nothing else.
  const [first] = action.runs.steps
  assert.ok(removedInputsStep(first), 'the removed-inputs step is not the first')
  const variable = input => `INPUT_${input.toUpperCase().replaceAll('-', '_')}`
  assert.deepEqual(
    Object.keys(first.env).toSorted(),
    [...removedInputs.map(entry => variable(entry.input)), 'INPUT_ARTIFACT_NAME'].toSorted(),
  )
  for (const entry of removedInputs) assert.equal(first.env[variable(entry.input)], `\${{ inputs.${entry.input} }}`)
  // No command has deprecated inputs left.
  for (const [command, file] of Object.entries(commands)) {
    const inputs = Object.entries(read(file).inputs ?? {})
    assert.deepEqual(
      inputs.filter(([, input]) => input.deprecationMessage).map(([name]) => name),
      [],
      command,
    )
  }
})

test('the commands that install the CLI name it as their cli-path output, from the step that installed it', () => {
  for (const [command, step] of [
    ['project', 'install'],
    ['compare', 'resolve'],
  ]) {
    const action = read(commands[command])
    assert.equal(action.outputs['cli-path']?.value, `\${{ steps.${step}.outputs.cli-path }}`, command)
    assert.ok(
      action.runs.steps.some(value => value.id === step),
      `${command} has no ${step} step`,
    )
  }
})

test("each command runs this repository's scripts from its own copy, pins the actions it uses, and passes expressions through env", () => {
  const all = new Set()
  for (const [command, file] of Object.entries(commands)) {
    const action = read(file)
    assert.equal(action.runs.using, 'composite', command)
    assert.equal(action.author, 'GitHub Next', command)
    const prefix = command === 'project' ? '' : '../'
    for (const step of action.runs.steps) {
      if (step.run) {
        assert.equal(step.run.includes('${{'), false, `${command}: expressions must enter through env, not shell text`)
        for (const [, script] of step.run.matchAll(/"\$GITHUB_ACTION_PATH\/([^"]+)"/gu)) {
          assert.ok(script.startsWith(`${prefix}packages/integrations/github-action/src/`), `${command} runs ${script}`)
          assert.ok(existsSync(path.join(root, path.dirname(file), script)), `${command} runs ${script}, which doesn't exist`)
        }
      }
      if (step.uses) {
        assert.match(step.uses, /^[\w-]+\/[\w./-]+@[a-f0-9]{40}$/u, `${command} must pin ${step.uses} to a commit`)
        all.add(step.uses)
      }
    }
  }
  // The workflow dependency lockfile locks them for CI's `uses: ./` of each command through a never-run composite action.
  const dependencies = new Set(read('.github/actions/action-dependencies/action.yml').runs.steps.map(step => step.uses))
  assert.deepEqual([...dependencies].toSorted(), [...all].toSorted())
})

test("Dependabot's security updates for actions scan every command's directory, so they move each pinned SHA together", () => {
  const actions = read('.github/dependabot.yml').updates.find(update => update['package-ecosystem'] === 'github-actions')
  for (const file of Object.values(commands)) {
    assert.ok(actions.directories.includes(path.posix.join('/', path.posix.dirname(file))), `.github/dependabot.yml must scan ${file}`)
  }
  assert.ok(actions.directories.includes('/.github/actions/*'), '.github/dependabot.yml must scan the composite actions')
})
