// A renderer's own details of a selected rule (the `details` message), for the hosts' building-block stories.
import type {DetailsSection} from '@githubnext/projections-renderer-sdk/protocol'

/** A permission rule's details in a comparison: its reworded description, its clauses as lines, and its settings. */
export const sampleRendererDetails: DetailsSection[] = [
  {
    items: [
      {
        type: 'passage',
        text: 'Lets the agent push to a branch it created, after it runs `npm test`.',
        before: 'Lets the agent push to any branch.',
      },
    ],
  },
  {
    title: 'Covers',
    items: [
      {type: 'line', text: 'Pushes to a branch the agent created'},
      {
        type: 'line',
        text: 'Asks before running `gh pr edit --body-file`',
        change: 'modified',
        before: 'Asks before editing a pull request',
      },
      {type: 'line', text: 'Explains each push in the pull request', change: 'added'},
      {type: 'line', text: 'Force-pushes when a rebase needs it', change: 'removed'},
    ],
  },
  {
    title: 'Grader',
    items: [
      {type: 'field', label: 'Model', value: 'gpt-5', font: 'code', change: 'modified', before: 'gpt-4.1'},
      {type: 'field', label: 'Threshold', value: 'At least 4 of 5 examples', change: 'added'},
      {type: 'field', label: 'Prompt', value: 'Judge whether the reply asks first.'},
    ],
  },
]
