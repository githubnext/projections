// The Projections Action's deprecated inputs, and the warnings that name what replaces them. No dependencies.
import {defaultSnapshotsMessage, defaultSnapshotsPath} from './publish-target.mjs'

/**
 * The Projections Action's inputs that do more than project the checked-out commit, each now an input of another
 * command. They keep working for one release, with a warning, and are then removed: `unset` is the value that leaves
 * one off, and `replacement` the input of the command that replaces it (`publish`'s, at `githubnext/projections/publish`).
 */
export const deprecatedInputs = [
  {input: 'snapshots-commit', unset: 'false', command: 'publish'},
  {input: 'snapshots-path', unset: defaultSnapshotsPath, command: 'publish', replacement: 'path'},
  {input: 'snapshots-commit-message', unset: defaultSnapshotsMessage, command: 'publish', replacement: 'message'},
  {input: 'snapshots-branch', unset: '', command: 'publish', replacement: 'branch'},
]

/** Text for a workflow command's message: `%`, CR and LF escaped, so a message can span lines. */
const commandText = value => String(value).replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A')

/** A YAML scalar that reads back as `value`, quoted where YAML would read it otherwise. */
const yamlScalar = value =>
  /^[\w./-]+$/u.test(value) && !/^(?:true|false|null|yes|no|on|off|~|[\d.]+)$/iu.test(value) ? value : JSON.stringify(value)

/**
 * The warning annotations for the deprecated inputs a workflow sets (`values` maps each input to its value), one per
 * replacing command: which inputs, and the job that replaces them, with their values carried over.
 */
export function deprecationWarnings(values) {
  const used = deprecatedInputs.filter(entry => (values[entry.input] ?? entry.unset) !== entry.unset)
  return [...new Set(used.map(entry => entry.command))].map(command => {
    const inputs = used.filter(entry => entry.command === command)
    const carried = inputs.filter(entry => entry.replacement)
    const example = [
      `${command}:`,
      '  needs: projections # the job that runs githubnext/projections',
      '  runs-on: ubuntu-latest',
      '  permissions:',
      '    contents: write',
      '  steps:',
      `    - uses: githubnext/projections/${command}@v0`,
      ...(carried.length
        ? ['      with:', ...carried.map(entry => `        ${entry.replacement}: ${yamlScalar(values[entry.input])}`)]
        : []),
    ]
    const names = inputs.map(entry => entry.input).join(', ')
    const message = `${names} ${inputs.length === 1 ? 'is' : 'are'} deprecated and will be removed in the next release: the Projections Action only projects the commit the job checked out. Use githubnext/projections/${command}@v0 in a job of its own, the one that needs contents: write, after the job that runs the Action (docs/setup/ci.md#publishing-snapshots):\n\n${example.join('\n')}`
    return `::warning title=Projections: deprecated input::${commandText(message)}`
  })
}
