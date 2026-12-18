// The GitHub Action reference, from action.yml and each other command's <command>/action.yml.
import {readFile} from 'node:fs/promises'
import {join} from 'node:path'
import {parse as parseYaml} from 'yaml'
import {code, header, outDir, root, sentence, table, to} from './shared.mjs'

/** The Action's commands besides the project command at the root, each in a directory of its own. */
const commands = ['publish', 'compare', 'comment', 'artifact']

/** A setup page for a command, linked after its description. */
const guides = {artifact: ['Pull request artifacts', 'docs/setup/pull-request-artifacts.md']}
const guide = command => (guides[command] ? ` See [${guides[command][0]}](${to(guides[command][1])}).` : '')

const example = (uses, inputs) =>
  `\`\`\`yaml
- uses: ${uses}
  with:
    ${inputs[0][0]}: ${inputs[0][1].default === '' ? "''" : inputs[0][1].default}
\`\`\``

/** A command's inputs and outputs, as tables. */
function reference(manifest, level) {
  const inputs = Object.entries(manifest.inputs ?? {})
  const outputs = Object.entries(manifest.outputs ?? {})
  return `${level} Inputs

Every input is optional.

${table(
  ['Input', 'Default', 'Description'],
  inputs.map(([name, input]) => [
    code(name),
    input.default === '' || input.default === undefined ? '' : code(input.default),
    sentence(input.description),
  ]),
)}

${level} Outputs

${table(
  ['Output', 'Description'],
  outputs.map(([name, output]) => [code(name), sentence(output.description)]),
)}`
}

export async function action() {
  const read = async file => parseYaml(await readFile(join(root, file), 'utf8'))
  const manifest = await read('action.yml')
  const others = await Promise.all(commands.map(async command => [command, await read(`${command}/action.yml`)]))
  const page = `${header(['action.yml', ...commands.map(command => `${command}/action.yml`)])}# GitHub Action reference

${sentence(manifest.description)} The Action is \`githubnext/projections\`, a ${manifest.runs.using} action; see
[Add Projections to CI](${to('docs/setup/ci.md')}) for how to set it up. That is the project command; each other
command is an action in a directory of its own: ${others.map(([command]) => `[\`${command}\`](#${command})`).join(', ')}.

${example('githubnext/projections@v0', Object.entries(manifest.inputs))}

${reference(manifest, '##')}
${others
  .map(
    ([command, other]) => `
## ${command}

${sentence(other.description)}${guide(command)}

${example(`githubnext/projections/${command}@v0`, Object.entries(other.inputs))}

${reference(other, '###')}
`,
  )
  .join('')}`
  return {[`${outDir}/github-action.md`]: page}
}
