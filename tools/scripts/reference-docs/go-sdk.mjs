// The Go SDK reference, read by the go-public-api extractor with the Go toolchain on PATH.
import {spawnSync} from 'node:child_process'
import {readFile} from 'node:fs/promises'
import {join} from 'node:path'
import {apiPage, firstParagraph} from './api.mjs'
import {extract, fail, outDir, root, to} from './shared.mjs'

const module = 'packages/extractors/sdk-go'

/**
 * A Go doc comment as Markdown: the comment lines directly above a declaration, their markers removed, indented lines
 * as Go code blocks and doc links (`[Name]`, `[Type.Method]`) as code.
 */
export function goDocComment(lines) {
  const out = []
  let block = false
  for (const raw of lines) {
    const line = raw.replace(/^\s*\/\/ ?/u, '')
    const code = /^\t/u.test(line)
    if (code && !block) out.push('```go')
    if (!code && block) out.push('```')
    block = code
    out.push(code ? line.slice(1) : line.replaceAll(/\[(\*?[A-Z]\w*(?:\.\w+)?)\](?![([])/gu, '`$1`'))
  }
  if (block) out.push('```')
  return out.join('\n').trim()
}

/** Documentation comments by `file:line` of the declaration they precede. */
async function goDocs(extraction) {
  const docs = new Map()
  const sources = new Map()
  for (const entity of extraction.entities) {
    const evidence = entity.evidence?.[0]
    const line = evidence?.location?.line
    if (!evidence?.source || !line) continue
    if (!sources.has(evidence.source)) sources.set(evidence.source, (await readFile(join(root, evidence.source), 'utf8')).split('\n'))
    const text = sources.get(evidence.source)
    let start = line - 1
    while (start > 0 && /^\s*\/\//u.test(text[start - 1])) start--
    const doc = goDocComment(text.slice(start, line - 1))
    if (doc) docs.set(`${evidence.source}:${line}`, doc)
  }
  return docs
}

export async function goApi() {
  const check = spawnSync('go', ['version'], {cwd: root, encoding: 'utf8'})
  if (check.status !== 0) {
    fail('The Go SDK reference reads the module with go-public-api, which needs Go 1.24 or newer on PATH (https://go.dev/dl/)')
  }
  // Loading Go packages runs the Go toolchain, so the extractor needs trust.
  const extraction = extract('go-public-api', {module, patterns: ['./...']}, {trusted: true})
  const packageEntity = extraction.entities.find(entity => entity.kind === 'package' && entity.label.endsWith('/extractor'))
  if (!packageEntity) fail(`go-public-api found no extractor package in ${module}`)
  // The package's declarations are the page's top-level items, grouped rather than nested under it.
  const declarations = {
    ...extraction,
    entities: extraction.entities.filter(entity => entity.kind !== 'package'),
    relationships: extraction.relationships.filter(relationship => relationship.from !== packageEntity.id),
  }
  const docs = await goDocs(declarations)
  const packageDoc = []
  for (const line of (await readFile(join(root, module, 'extractor/doc.go'), 'utf8')).split('\n')) {
    if (!line.startsWith('//')) break
    packageDoc.push(line)
  }
  const kinds = {type: 'Types', function: 'Functions', constant: 'Constants', variable: 'Variables'}
  return {
    [`${outDir}/go-extractor-sdk.md`]: apiPage({
      title: 'Go extractor SDK API',
      intro: `The public API of the \`${packageEntity.label}\` package. Read with the \`go-public-api\` extractor, the same
way it shows your modules' APIs; descriptions are the sources' doc comments. Start with
[the guide](${to(`${module}/README.md`)}).\n\n> ${firstParagraph(goDocComment(packageDoc))}`,
      sources: [`${module}/extractor`, 'via go-public-api'],
      extraction: declarations,
      docs,
      language: 'go',
      group: entity => kinds[entity.kind],
    }),
  }
}
