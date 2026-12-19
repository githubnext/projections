// The TypeScript extractor SDK's reference, from its public API: `@githubnext/projections-sdk/extractor` and the
// entries beside it.
import {apiPage, typescriptDocs} from './api.mjs'
import {code, extract, outDir, to} from './shared.mjs'

/** The entries an extractor imports, each with its source and its section's heading. */
const entries = {
  './extractor': {file: 'packages/sdk/src/extractor.ts', title: 'Extractor'},
  './extractor/options': {file: 'packages/sdk/src/extractor/options.ts', title: 'Options'},
  './extractor/testing': {file: 'packages/sdk/src/extractor/testing.ts', title: 'Testing'},
}

export async function typescriptSdk() {
  const publicName = '@githubnext/projections-sdk'
  const entrypoints = Object.fromEntries(Object.entries(entries).map(([subpath, {file}]) => [subpath, file]))
  const extraction = extract('typescript-public-api', {tsconfig: 'packages/sdk/tsconfig.extractor.json', entrypoints}, {trusted: true})
  const sources = [...new Set(extraction.entities.flatMap(entity => entity.evidence ?? []).map(evidence => evidence.source))]
  const docs = await typescriptDocs(sources.filter(file => !file.includes('node_modules')))
  const section = entity => {
    const entry = entries[entity.data?.subpath]
    return entry && entity.kind !== 'member' ? `${entry.title} (${code(`${publicName}${entity.data.subpath.slice(1)}`)})` : undefined
  }
  return {
    [`${outDir}/typescript-extractor-sdk.md`]: apiPage({
      title: 'TypeScript extractor SDK API',
      intro: `The public API for extractors written in TypeScript or JavaScript: \`${publicName}/extractor\` (the request,
the extraction, failures and warnings, and the pipeline an extractor runs: named stages sharing a context, and the
graph they add items to), \`${publicName}/extractor/options\` (typed options from the definition's \`inputs\`) and
\`${publicName}/extractor/testing\` (fixtures, golden files and the check for stages added on top of an extractor's).
Read with the \`typescript-public-api\` extractor; descriptions are the sources' documentation comments. Start with
[write an extractor in TypeScript](${to('docs/guides/write-an-extractor.md')}).`,
      sources: ['packages/sdk/src/extractor.ts', 'via typescript-public-api'],
      extraction,
      docs,
      language: 'ts',
      group: section,
    }),
  }
}
