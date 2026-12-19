// `decisions`: the settled decisions, invariants and principles (.decisions/) relevant to a topic or a change.
import {Cli, z} from 'incur'
import {decisionsReport} from './commands/decisions.ts'
import {guard, next} from './outcome.ts'
import {decisionResults} from './constants.ts'

const since = z.string().optional().describe('Compare with this ref instead of the merge base')

export function decisionsCommand(root: string) {
  return Cli.create('decisions', {
    description:
      'The settled decisions, invariants and principles (.decisions/) relevant to a topic or a change: ID, title, the decision in a line and its record',
    hint: 'Before feature work or a bug fix, run `decisions --changed` and `decisions <topic>`, and follow what they return.',
    args: z.object({words: z.array(z.string()).default([]).describe('A topic: matched against titles, keywords and text, ranked')}),
    options: z.object({
      changed: z
        .boolean()
        .default(false)
        .describe('Decisions governing the files changed since the merge base, and every invariant and principle'),
      paths: z.array(z.string()).default([]).describe('Decisions governing these paths or globs, and every invariant and principle'),
      all: z.boolean().default(false).describe('Every decision'),
      includeSuperseded: z.boolean().default(false).describe('Superseded decisions too, for their history'),
      since,
      limit: z.number().default(decisionResults).describe('Most matches for a topic'),
    }),
    examples: [
      {options: {changed: true}, description: 'Before working on a change'},
      {args: {words: ['ci', 'toolchains']}, description: 'A topic'},
      {options: {paths: ['packages/extractors/**']}, description: 'An area'},
    ],
    output: z.object({
      count: z.number(),
      decisions: z.array(
        z.object({
          id: z.string(),
          title: z.string(),
          kind: z.string(),
          status: z.string().optional(),
          decision: z.string(),
          file: z.string(),
          why: z.string().optional(),
        }),
      ),
      warnings: z.array(z.string()).optional(),
      next,
    }),
    run: c => guard(() => decisionsReport(root, c.args.words, c.options)),
  })
}
