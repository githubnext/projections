// The Projections Action's deprecated inputs, and the warnings that name what replaces them. No dependencies.
import {defaultSnapshotsMessage, defaultSnapshotsPath} from './publish-target.mjs'

/**
 * The Projections Action's inputs that do more than project the checked-out commit, each now an input of another
 * command. They keep working for one release, with a warning, and are then removed: `unset` is the value that leaves
 * one off, `replacement` the input of the command that replaces it (`publish`'s, at `githubnext/projections/publish`),
 * `event` the event it acted on and `needs` the input without which it did nothing.
 */
export const deprecatedInputs = [
  {input: 'comment', unset: 'false', command: 'comment', event: 'pull_request'},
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

/** The steps of the publish job that replace the inputs that acted, one for each event, each keeping what it did. */
function publishSteps(enabled, values, artifact) {
  return [...new Set(enabled.map(entry => entry.event))].flatMap(event => {
    const carried = [
      ...(artifact === defaultArtifactName ? [] : [['artifact-name', `${artifact}-snapshots`]]),
      ...enabled.filter(entry => entry.event === event && entry.replacement).map(entry => [entry.replacement, values[entry.input]]),
    ]
    return [
      `    - if: github.event_name == '${event}'`,
      '      uses: githubnext/projections/publish@v0',
      ...(carried.length ? ['      with:', ...carried.map(([name, value]) => `        ${name}: ${yamlString(value)}`)] : []),
    ]
  })
}

/**
 * What replaces each command's deprecated inputs: why, where it is documented, and the example that shows it (lines
 * of YAML; none when the inputs did nothing), given the inputs that acted, their values and the Action's artifact-name.
 */
const replacements = {
  publish: {
    why: 'in a job of its own, the one that needs contents: write, after the job that runs the Action',
    docs: 'docs/setup/ci.md#publishing-snapshots',
    example: (enabled, values, artifact) => {
      const steps = publishSteps(enabled, values, artifact)
      if (!steps.length) return []
      return [
        'publish:',
        '  needs: projections # the job that runs githubnext/projections',
        '  runs-on: ubuntu-latest',
        '  permissions:',
        '    contents: write',
        '  steps:',
        ...steps,
      ]
    },
  },
  comment: {
    why: "through the pull request workflow, which compares the pull request's run with the base branch's and comments with what changed, in a workflow of its own that runs when the Projections workflow completes",
    docs: 'docs/setup/ci.md#pull-request-comments',
    example: (enabled, values, artifact) => [
      'on:',
      '  workflow_run:',
      '    workflows: [Projections] # the workflow that runs githubnext/projections',
      '    types: [completed]',
      'jobs:',
      '  pull-request:',
      "    if: github.event.workflow_run.event == 'pull_request'",
      '    uses: githubnext/projections/.github/workflows/pull-request.yml@v0',
      '    permissions:',
      '      actions: read',
      '      contents: write',
      '      pull-requests: write',
      ...(artifact === defaultArtifactName ? [] : ['    with:', `      artifact-name: ${yamlString(artifact)}`]),
    ],
  },
}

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
    const {why, docs, example} = replacements[command]
    const lines = example(
      acting.filter(entry => entry.command === command),
      values,
      artifact,
    )
    const names = inputs.map(entry => entry.input).join(', ')
    const verb = inputs.length === 1 ? 'is' : 'are'
    const deprecated = `${names} ${verb} deprecated and will be removed in the next release: the Projections Action only projects the commit the job checked out.`
    if (!lines.length) {
      const message = `${deprecated} Without ${inputs[0].needs}, ${verb === 'is' ? 'it does' : 'they do'} nothing: remove ${verb === 'is' ? 'it' : 'them'}.`
      return `::warning title=Projections: deprecated input::${commandText(message)}`
    }
    const message = `${deprecated} Use githubnext/projections/${command}@v0 ${why} (${docs}):\n\n${lines.join('\n')}`
    return `::warning title=Projections: deprecated input::${commandText(message)}`
  })
}
