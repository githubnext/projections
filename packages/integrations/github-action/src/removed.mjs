// The Projections Action's removed inputs, and the errors that name what replaces them. No dependencies.

/** The release that removed them, after one release of warnings. */
export const removedIn = '0.8.0'

/**
 * The Projections Action's inputs that did more than project the checked-out commit, each now an input of another
 * command. Deprecated in 0.6.0 and removed in 0.8.0: a workflow that still sets one fails, naming what replaces it.
 * `inert` is the value with which it did nothing (its old default), `command` the command that replaces it (at
 * `githubnext/projections/<command>`), `replacement` that command's input, `event` the event it acted on and `needs` the
 * input without which it did nothing.
 */
export const removedInputs = [
  {input: 'comment', inert: 'false', command: 'comment', event: 'pull_request'},
  {input: 'snapshots-commit', inert: 'false', command: 'publish', event: 'push'},
  {
    input: 'snapshots-path',
    inert: '.github/projections/snapshots',
    command: 'publish',
    replacement: 'path',
    event: 'push',
    needs: 'snapshots-commit',
  },
  {
    input: 'snapshots-commit-message',
    inert: 'Update Projections snapshots',
    command: 'publish',
    replacement: 'message',
    event: 'push',
    needs: 'snapshots-commit',
  },
  {input: 'snapshots-branch', inert: '', command: 'publish', replacement: 'branch', event: 'pull_request'},
]

/** Text for a workflow command's message: `%`, CR and LF escaped, so a message can span lines. */
const commandText = value => String(value).replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A')

/** A YAML string that reads back as `value`: always quoted, so YAML never reads it as a number or a boolean. */
const yamlString = value => JSON.stringify(String(value))

/** The Action's artifact-name, whose snapshots artifact publish downloads: `<artifact-name>-snapshots`. */
const defaultArtifactName = 'projections'

/** The steps of the publish job that replace the inputs that acted, one for each event, each keeping what it did. */
function publishSteps(acting, values, artifact) {
  return [...new Set(acting.map(entry => entry.event))].flatMap(event => {
    const carried = [
      ...(artifact === defaultArtifactName ? [] : [['artifact-name', `${artifact}-snapshots`]]),
      ...acting.filter(entry => entry.event === event && entry.replacement).map(entry => [entry.replacement, values[entry.input]]),
    ]
    return [
      `    - if: github.event_name == '${event}'`,
      '      uses: githubnext/projections/publish@v0',
      ...(carried.length ? ['      with:', ...carried.map(([name, value]) => `        ${name}: ${yamlString(value)}`)] : []),
    ]
  })
}

/**
 * What replaces each command's removed inputs: why, where it is documented, and the example that shows it (lines of
 * YAML; none when the inputs did nothing), given the inputs that acted, their values and the Action's artifact-name.
 */
const replacements = {
  publish: {
    why: 'in a job of its own, the one that needs contents: write, after the job that runs the Action',
    docs: 'docs/setup/ci.md#publishing-snapshots',
    example: (acting, values, artifact) => {
      const steps = publishSteps(acting, values, artifact)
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
    docs: 'docs/setup/pull-request-comments.md',
    example: (acting, values, artifact) => {
      if (!acting.length) return []
      return [
        'on:',
        '  workflow_run:',
        '    workflows: [Projections] # the workflow that runs githubnext/projections',
        '    types: [completed]',
        'jobs:',
        '  pull-request:',
        '    uses: githubnext/projections/.github/workflows/pull-request.yml@v0',
        '    permissions:',
        '      actions: read',
        '      contents: write',
        '      pull-requests: write',
        ...(artifact === defaultArtifactName ? [] : ['    with:', `      artifact-name: ${yamlString(artifact)}`]),
      ]
    },
  },
}

/**
 * The error annotations for the removed inputs a workflow still sets (`values` maps each input to its value, empty
 * when it isn't set), one per replacing command: which inputs, and the job that replaces them, with their values
 * carried over. `artifactName` is the Action's artifact-name, whose snapshots the replacing publish job downloads.
 */
export function removedInputErrors(values, artifactName) {
  const present = removedInputs.filter(entry => (values[entry.input] ?? '') !== '')
  const acted = entry => values[entry.input] !== entry.inert
  // An input whose input it needs is off did nothing, and the replacement does nothing for it either.
  const acting = present.filter(
    entry => acted(entry) && (!entry.needs || present.some(other => other.input === entry.needs && acted(other))),
  )
  const artifact = artifactName || defaultArtifactName
  return [...new Set(present.map(entry => entry.command))].map(command => {
    const inputs = present.filter(entry => entry.command === command)
    const {why, docs, example} = replacements[command]
    const lines = example(
      acting.filter(entry => entry.command === command),
      values,
      artifact,
    )
    const several = inputs.length > 1
    const names = inputs.map(entry => entry.input).join(', ')
    const removed = `${names} ${several ? 'were' : 'was'} removed from the Projections Action in ${removedIn}: it only projects the commit the job checked out.`
    const them = several ? 'them' : 'it'
    if (!lines.length) {
      const message = `${removed} ${several ? 'They' : 'It'} did nothing as set, even before: remove ${them} from the step.`
      return `::error title=Projections: removed input::${commandText(message)}`
    }
    const message = `${removed} Remove ${them} from the step, and use githubnext/projections/${command}@v0 ${why} (${docs}):\n\n${lines.join('\n')}`
    return `::error title=Projections: removed input::${commandText(message)}`
  })
}
