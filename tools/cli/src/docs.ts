// `docs search` and `docs read`: the repository's Markdown, locally.
import {Cli, z} from 'incur'
import {docsRead, docsSearch} from './commands/docs.ts'
import {guard, next} from './outcome.ts'
import {docsReadMaxLines, docsSearchResults} from './constants.ts'

export function docsCommands(root: string) {
  const docs = Cli.create('docs', {description: 'Search and read the repository’s Markdown, locally'})
  docs.command('search', {
    description: 'Rank Markdown files by the query words (titles, headings, descriptions and text)',
    args: z.object({query: z.string().describe('Words to look for')}),
    options: z.object({limit: z.number().default(docsSearchResults).describe('Most results')}),
    examples: [{args: {query: 'comparator tests'}, description: 'Where comparator tests are described'}],
    output: z.object({
      query: z.string(),
      hits: z.array(z.object({path: z.string(), title: z.string(), section: z.string().optional(), line: z.number(), snippet: z.string()})),
      next,
    }),
    run: c => guard(() => docsSearch(root, c.args.query, c.options.limit)),
  })
  docs.command('read', {
    description: 'Print a Markdown file by path or title, or one section of it',
    args: z.object({target: z.string().describe('A path (or unique suffix) or a title')}),
    options: z.object({
      section: z.string().optional().describe('Only the section under this heading'),
      maxLines: z.number().default(docsReadMaxLines).describe('Most lines to print; the rest is summarised by its headings'),
    }),
    examples: [
      {args: {target: 'CONTRIBUTING.md'}, options: {section: 'Invariants'}, description: 'One section'},
      {args: {target: 'contracts'}, description: 'By title'},
    ],
    output: z.object({
      path: z.string(),
      title: z.string(),
      lines: z.number(),
      text: z.string(),
      truncated: z.boolean(),
      headings: z.array(z.string()).optional(),
      next,
    }),
    run: c => guard(() => docsRead(root, c.args.target, {section: c.options.section, maxLines: c.options.maxLines})),
  })
  return docs
}
