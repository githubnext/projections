// The Projections Action's deprecated inputs, and the warnings that name what replaces them. No dependencies.
import {defaultSnapshotsMessage, defaultSnapshotsPath} from './publish-target.mjs'

/**
 * The Projections Action's inputs that do more than project the checked-out commit, each now an input of another
 * command. They keep working for one release, with a warning, and are then removed: `unset` is the value that leaves
 * one off, `replacement` the input of the command that replaces it (`publish`'s, at `githubnext/projections/publish`),
 * `event` the event it acted on and `needs` the input without which it did nothing.
 */
export const deprecatedInputs = [
  {input: 'snapshots-commit', unset: 'false', command: 'publish', event: 'push'},
  {
    input: 'snapshots-path',
    unset: defaultSnapshotsPath,
    command: 'publish',
    replacement: 'path',
    event: 'push',
    needs: 'snapshots-commit',
  },
  {
    input: 'snapshots-commit-message',
    unset: defaultSnapshotsMessage,
    command: 'publish',
    replacement: 'message',
    event: 'push',
    needs: 'snapshots-commit',
  },
  {input: 'snapshots-branch', unset: '', command: 'publish', replacement: 'branch', event: 'pull_request'},
]

/** Text for a workflow command's message: `%`, CR and LF escaped, so a message can span lines. */
const commandText = value => String(value).replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A')

/** A YAML string that reads back as `value`: always quoted, so YAML never reads it as a number or a boolean. */
const yamlString = value => JSON.stringify(String(value))

/** The Action's artifact-name, whose snapshots artifact publish downloads: `<artifact-name>-snapshots`. */
const defaultArtifactName = 'projections'

/**
 * The warning annotations for the deprecated inputs a workflow sets (`values` maps each input to its value), one per
 * replacing command: which inputs, and the job that replaces them, with their values carried over.
 */
export function deprecationWarnings(values) {
  const set = entry => (values[entry.input] ?? entry.unset) !== entry.unset
  const used = deprecatedInputs.filter(set)
  // An input whose input it needs is off did nothing, and the replacement does nothing for it either.
  const acting = used.filter(entry => !entry.needs || used.some(other => other.input === entry.needs))
  const artifact = values['artifact-name'] || defaultArtifactName
  return [...new Set(used.map(entry => entry.command))].map(command => {
    const inputs = used.filter(entry => entry.command === command)
    const enabled = acting.filter(entry => entry.command === command)
    // One step for each event an input acted on, so each keeps doing what it did on that event alone.
    const steps = [...new Set(enabled.map(entry => entry.event))].flatMap(event => {
      const carried = [
        ...(artifact === defaultArtifactName ? [] : [['artifact-name', `${artifact}-snapshots`]]),
        ...enabled.filter(entry => entry.event === event && entry.replacement).map(entry => [entry.replacement, values[entry.input]]),
      ]
      return [
        `    - if: github.event_name == '${event}'`,
        `      uses: githubnext/projections/${command}@v0`,
        ...(carried.length ? ['      with:', ...carried.map(([name, value]) => `        ${name}: ${yamlString(value)}`)] : []),
      ]
    })
    const names = inputs.map(entry => entry.input).join(', ')
    const verb = inputs.length === 1 ? 'is' : 'are'
    const deprecated = `${names} ${verb} deprecated and will be removed in the next release: the Projections Action only projects the commit the job checked out.`
    if (!steps.length) {
      const message = `${deprecated} Without ${inputs[0].needs}, ${verb === 'is' ? 'it does' : 'they do'} nothing: remove ${verb === 'is' ? 'it' : 'them'}.`
      return `::warning title=Projections: deprecated input::${commandText(message)}`
    }
    const example = [
      `${command}:`,
      '  needs: projections # the job that runs githubnext/projections',
      '  runs-on: ubuntu-latest',
      '  permissions:',
      '    contents: write',
      '  steps:',
      ...steps,
    ]
    const message = `${deprecated} Use githubnext/projections/${command}@v0 in a job of its own, the one that needs contents: write, after the job that runs the Action (docs/setup/ci.md#publishing-snapshots):\n\n${example.join('\n')}`
    return `::warning title=Projections: deprecated input::${commandText(message)}`
  })
}
