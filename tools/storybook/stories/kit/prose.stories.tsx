import type {Meta, StoryObj} from '@storybook/react-vite'
import {listDiff} from '@githubnext/projections-renderer-kit'
import {EntityCard, Fact, Facts, PassageDiff, ProseDiff, Stack, ValueList, type ValueItem} from '@githubnext/projections-renderer-kit/react'
import {KitPanels, type KitView} from '../../src/kit-panels.js'

/**
 * Prose that changed, as the renderer kit draws it in a renderer frame: a passage as a word diff (`ProseDiff`), a long
 * passage where it changed (`PassageDiff`) and a list of prose items as lines (`ValueList layout="lines"`, from
 * `listDiff`), in the diff and in each held pane of side by side, light and dark. Containers stay neutral: only the
 * words that changed take a change hue.
 */
const meta = {
  title: 'Renderer kit/Prose',
} satisfies Meta

export default meta
type Story = StoryObj<typeof meta>

const views: KitView[] = ['diff', 'before', 'after']
const noop = () => undefined

const passages = [
  {
    label: 'Asks',
    before: 'Asks the agent to keep the summary that reviewers read current, and never to run `gh pr edit --body-file` for it.',
    after:
      'Asks the agent to keep the summary and a correction of a claim its fix made untrue current, and never to run `gh pr edit --body` for it.',
  },
  {
    label: 'Grader',
    before: 'Passes when the reply names the pull request.',
    after: 'Fails unless the judge asks for confirmation before any push to a fork.',
  },
  {label: 'Note', before: undefined, after: 'Runs on every `pull_request` event, once per head commit.'},
]

const covers = {
  before: [
    'Editing the description when the workspace facts show the pull request is the tracked one, keeping every other part exactly as shown',
    'Running `npm run format` on files the change touched',
    'Opening a pull request',
    'Pushing to the default branch',
  ],
  after: [
    'Editing the description when the host context shows the pull request is the tracked one',
    'Running `npm run format` on files the change touched',
    'Opening a draft pull request with `create_pull_request`',
    'Replying to a review thread the change addresses',
  ],
}

/** The covers as lines, a held pane's only those its revision has, as a renderer passes them. */
const lines = (view: KitView): ValueItem[] =>
  listDiff(covers.before, covers.after)
    .filter(item => view === 'diff' || item.op !== (view === 'before' ? 'added' : 'removed'))
    .map(item => ({
      key: item.key,
      label: item.text,
      ...(item.op === 'same' ? {} : {change: item.op}),
      ...(item.was === undefined ? {} : {was: item.was}),
      entityId: `cover:${item.key}`,
    }))

export const WordDiff: Story = {
  name: 'Word diff',
  render: () => (
    <KitPanels
      views={views}
      render={() => (
        <Facts>
          {passages.map(passage => (
            <Fact key={passage.label} label={passage.label}>
              <ProseDiff before={passage.before} after={passage.after} />
            </Fact>
          ))}
        </Facts>
      )}
    />
  ),
}

/** Long passages, each changed in a place or two: a light edit, a rewrite, and two changes far apart. */
const longPassages = [
  {
    label: 'Retries',
    before:
      'The scheduler reads jobs from the `jobs.pending` queue. Each job carries its own deadline. A worker claims one job at a time. It retries a failed job twice, waiting a minute between tries. After the last try, the job moves to the dead-letter queue. Operators can replay it from there. Nothing is dropped silently. Every claim is logged.',
    after:
      'The scheduler reads jobs from the `jobs.pending` queue. Each job carries its own deadline. A worker claims one job at a time. It retries a failed job three times, waiting two minutes between tries. After the last try, the job moves to the dead-letter queue. Operators can replay it from there. Nothing is dropped silently. Every claim is logged.',
  },
  {
    label: 'Capacity',
    before:
      'The pool runs four workers. They share one database connection, so a busy hour queues jobs until a worker frees up. Metrics go to the `ops.metrics` dashboard.',
    after:
      'The pool runs four workers. Each region scales its own pool between two and twenty workers, following the length of its queue. Metrics go to the `ops.metrics` dashboard.',
  },
  {
    label: 'Ownership',
    before:
      'The platform team owns the scheduler. Changes go through a design review. The review meets on Tuesdays. Urgent fixes may skip it. Each fix still needs a second reviewer. Releases ship on Thursdays. A release note lists every change. Rollbacks need no review. The on-call engineer decides when to roll back.',
    after:
      'The platform team owns the scheduler and its runbooks. Changes go through a design review. The review meets on Tuesdays. Urgent fixes may skip it. Each fix still needs a second reviewer. Releases ship on Thursdays. A release note lists every change. Rollbacks need no review. The on-call engineer decides when to roll back, and files a note within a day.',
  },
]

export const Passages: Story = {
  name: 'Passage diff',
  render: () => (
    <KitPanels
      views={views}
      render={() => (
        <Facts>
          {longPassages.map(passage => (
            <Fact key={passage.label} label={passage.label}>
              <PassageDiff before={passage.before} after={passage.after} />
            </Fact>
          ))}
        </Facts>
      )}
    />
  ),
}

export const Lines: Story = {
  name: 'Lines of prose',
  render: () => (
    <KitPanels
      views={views}
      render={view => (
        <EntityCard
          id="clause:agent-merge/description"
          label="Description upkeep"
          kind="Clause"
          selected={false}
          onSelect={noop}
          change={{status: 'modified'}}
          emphasis={1}
          mark="modified"
        >
          <ValueList label="Covers" layout="lines" items={lines(view)} onSelect={noop} selectedId={null} />
        </EntityCard>
      )}
    />
  ),
}

/** Graders of an added stimulus: painted, they drain the card's fill; unpainted (`paint: false`), the card keeps it. */
const graders = (paint: boolean): ValueItem[] =>
  ['asks-before-pushing', 'names-the-pull-request', 'no-new-thread'].map(name => ({key: name, label: name, change: 'added', paint}))

export const Unpainted: Story = {
  name: 'Values marked by their card',
  render: () => (
    <KitPanels
      views={['diff']}
      render={() => (
        <Stack gap={3}>
          {[false, true].map(paint => (
            <EntityCard
              key={String(paint)}
              id={`stimulus:${String(paint)}`}
              label={paint ? 'Graders painted' : 'Graders unpainted (paint: false)'}
              kind="Stimulus"
              selected={false}
              onSelect={noop}
              change={{status: 'added'}}
              emphasis={1}
              mark="added"
            >
              <ValueList label="Graders" font="code" items={graders(paint)} />
            </EntityCard>
          ))}
        </Stack>
      )}
    />
  ),
}
