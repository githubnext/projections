// The Python extractor SDK's reference, read by the python-public-api extractor (Python 3.9 or newer on PATH), the same
// way it shows a team's Python packages: the `projections` module and `projections.testing`.
import {readFile} from 'node:fs/promises'
import {join} from 'node:path'
import {apiPage, firstParagraph} from './api.mjs'
import {code, extract, fail, outDir, root, to} from './shared.mjs'

const project = 'packages/cli/python'

/** The modules the page shows, each with its section's heading. */
const modules = {projections: 'Extractor', 'projections.testing': 'Testing'}

/** The body of the docstring that starts at `lines[start]`, if one does: its quotes removed, its indentation trimmed. */
export function docstringAt(lines, start) {
  const first = lines[start]?.trim() ?? ''
  const quote = /^r?("""|''')/iu.exec(first)?.[1]
  if (!quote) return undefined
  const body = []
  let text = first.slice(first.indexOf(quote) + 3)
  for (let index = start; index < lines.length; index++) {
    if (index > start) text = lines[index]
    const end = text.indexOf(quote)
    body.push(end >= 0 ? text.slice(0, end) : text)
    if (end >= 0) break
  }
  const indents = body
    .slice(1)
    .filter(line => line.trim())
    .map(line => /^\s*/u.exec(line)[0].length)
  const indent = indents.length ? Math.min(...indents) : 0
  return [body[0].trim(), ...body.slice(1).map(line => line.slice(indent))].join('\n').trim()
}

/**
 * A declaration's documentation from its source `lines`, the one on line `line` (1-based): a `def` or `class` its
 * docstring, after the signature however many lines it spans; anything else the `#:` comments directly above it.
 */
export function pythonDoc(lines, line) {
  let at = line - 1
  while (/^\s*@/u.test(lines[at] ?? '')) at++
  if (/^\s*(?:async\s+def|def|class)\s/u.test(lines[at] ?? '')) {
    let depth = 0
    for (; at < lines.length; at++) {
      for (const character of lines[at]) {
        if ('([{'.includes(character)) depth++
        else if (')]}'.includes(character)) depth--
      }
      if (depth === 0 && /:\s*(?:#.*)?$/u.test(lines[at])) break
    }
    let next = at + 1
    while (next < lines.length && !lines[next].trim()) next++
    return docstringAt(lines, next)
  }
  const comments = []
  for (let above = line - 2; above >= 0 && /^\s*#:/u.test(lines[above]); above--) comments.unshift(lines[above].replace(/^\s*#:\s?/u, ''))
  if (comments.length === 0) return undefined
  return comments.join('\n')
}

/** Documentation by `file:line` of the declaration it belongs to. */
async function pythonDocs(extraction) {
  const docs = new Map()
  const sources = new Map()
  for (const entity of extraction.entities) {
    const evidence = entity.evidence?.[0]
    const line = evidence?.location?.line
    if (!evidence?.source || !line) continue
    if (!sources.has(evidence.source)) sources.set(evidence.source, (await readFile(join(root, evidence.source), 'utf8')).split('\n'))
    const doc = pythonDoc(sources.get(evidence.source), line)
    if (doc) docs.set(`${evidence.source}:${line}`, doc)
  }
  return docs
}

export async function pythonApi() {
  const extraction = extract('python-public-api', {root: project})
  const moduleOf = new Map()
  for (const relationship of extraction.relationships) {
    const module = extraction.entities.find(entity => entity.id === relationship.from && entity.kind === 'module')
    if (module) moduleOf.set(relationship.to, module.label)
  }
  const sdk = extraction.entities.find(entity => entity.kind === 'module' && entity.label === 'projections')
  if (!sdk) fail(`python-public-api found no projections module in ${project}`)
  const docs = await pythonDocs(extraction)
  const intro = docstringAt((await readFile(join(root, sdk.evidence[0].source), 'utf8')).split('\n'), 0)
  return {
    [`${outDir}/python-extractor-sdk.md`]: apiPage({
      title: 'Python extractor SDK API',
      intro: `The public API of \`githubnext-projections\`, the Python extractor SDK: the \`projections\` module (the request,
the extraction, failures and warnings, tools, token estimates, generated values and the pipeline an extractor runs) and
\`projections.testing\` (fixtures, golden files and the check for stages added on top of an extractor's). Read with the
\`python-public-api\` extractor, the same way it shows your packages' APIs; descriptions are the sources' docstrings and
\`#:\` comments. Start with [the guide](${to(`${project}/README.md`)}).\n\n> ${firstParagraph(intro)}`,
      sources: [`${project}/projections`, 'via python-public-api'],
      extraction,
      docs,
      language: 'python',
      skip: entity => entity.kind === 'module',
      group: entity => {
        const module = moduleOf.get(entity.id)
        return modules[module] && `${modules[module]} (${code(module)})`
      },
    }),
  }
}
