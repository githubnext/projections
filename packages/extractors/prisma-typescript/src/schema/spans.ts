// A light scanner for what Prisma's DMMF leaves out of a schema: where each block, field and block attribute is
// (DMMF has no source locations), which blocks are views, the database schema an enum's `@@schema` names, and, for
// Prisma 5 (whose DMMF has neither), a field's native type (`@db.*`, or the datasource's own name) and its relation's `onUpdate`. It reads only lines
// that Prisma has already validated: it never decides what the schema means, only where Prisma's model came from.

/** Where something is: a schema file and a 1-based line. */
export interface Location {
  readonly file: string
  readonly line: number
}

/** A block attribute (`@@index`, `@@unique`, `@@id`, `@@fulltext`, …) and where it is. */
export interface BlockAttribute extends Location {
  readonly name: string
}

/** What the scanner found of a field: where it is, and its native type and `onUpdate` as written. */
export interface ScannedField extends Location {
  /** `@db.VarChar(200)` as `['VarChar', ['200']]`. */
  readonly nativeType?: readonly [string, readonly string[]]
  readonly onUpdate?: string
}

/** A `model`, `view`, `enum` or `type` block: where it is, its fields or values, block attributes and `@@schema`. */
export interface ScannedBlock extends Location {
  readonly keyword: string
  readonly name: string
  readonly fields: ReadonlyMap<string, ScannedField>
  readonly attributes: readonly BlockAttribute[]
  readonly schema?: string
}

/** Every block of a schema's files, by keyword and name (`model:User`), and the datasource's provider as written. */
export interface Spans {
  readonly blocks: ReadonlyMap<string, ScannedBlock>
  readonly provider?: string
}

const BLOCK = /^\s*(model|view|enum|type|datasource|generator)\s+(\w+)\s*\{/u
const FIELD = /^\s*(\w+)\b/u
const ATTRIBUTE = /^\s*@@(\w+)/u
const SCHEMA = /^\s*@@schema\(\s*"([^"]*)"\s*\)/u
// The qualifier is the datasource's name, `db` by convention; Prisma has already checked it.
const NATIVE = /@\w+\.(\w+)(?:\(([^)]*)\))?/u
const ON_UPDATE = /\bonUpdate\s*:\s*(\w+)/u
const PROVIDER = /^\s*provider\s*=\s*"([^"]*)"/u

/** A line without its `//` comment, outside strings. */
function code(line: string): string {
  let quoted = false
  for (let index = 0; index < line.length; index++) {
    const character = line[index]
    if (character === '\\' && quoted) index++
    else if (character === '"') quoted = !quoted
    else if (!quoted && character === '/' && line[index + 1] === '/') return line.slice(0, index)
  }
  return line
}

/** `text` with each string literal's contents blanked, so attribute patterns match only code; positions are kept. */
function unquoted(text: string): string {
  let quoted = false
  let result = ''
  for (let index = 0; index < text.length; index++) {
    const character = text[index] ?? ''
    if (quoted && character === '\\') {
      result += '  '
      index++
    } else if (character === '"') {
      quoted = !quoted
      result += character
    } else result += quoted ? ' ' : character
  }
  return result
}

interface Open {
  keyword: string
  name: string
  file: string
  line: number
  fields: Map<string, ScannedField>
  attributes: BlockAttribute[]
  schema?: string
}

function scanField(text: string, file: string, line: number): ScannedField {
  const masked = unquoted(text)
  const native = NATIVE.exec(masked)
  const onUpdate = ON_UPDATE.exec(masked)?.[1]
  // The arguments as written, from the same positions of the original text.
  const written =
    native?.[2] === undefined ? '' : text.slice(native.index + native[0].length - native[2].length - 1, native.index + native[0].length - 1)
  const args = written.trim() ? written.split(',').map(argument => argument.trim().replace(/^"(.*)"$/u, '$1')) : []
  return {
    file,
    line,
    ...(native?.[1] === undefined ? {} : {nativeType: [native[1], args] as const}),
    ...(onUpdate === undefined ? {} : {onUpdate}),
  }
}

function scanLine(open: Open, text: string, line: number): void {
  const schema = SCHEMA.exec(text)?.[1]
  if (schema !== undefined) open.schema = schema
  const attribute = ATTRIBUTE.exec(text)?.[1]
  if (attribute !== undefined) {
    open.attributes.push({name: attribute, file: open.file, line})
    return
  }
  const field = FIELD.exec(text)?.[1]
  if (field !== undefined && !open.fields.has(field)) open.fields.set(field, scanField(text, open.file, line))
}

/** Scans `files`, each its path and text, as Prisma reads them together. */
export function scan(files: readonly (readonly [string, string])[]): Spans {
  const blocks = new Map<string, ScannedBlock>()
  let provider: string | undefined
  for (const [file, source] of files) {
    let open: Open | undefined
    for (const [index, raw] of source.split(/\r?\n/u).entries()) {
      const text = code(raw)
      const line = index + 1
      const start = BLOCK.exec(text)
      if (!open && start?.[1] !== undefined && start[2] !== undefined) {
        open = {keyword: start[1], name: start[2], file, line, fields: new Map(), attributes: []}
      } else if (open && text.trim().startsWith('}')) {
        blocks.set(`${open.keyword}:${open.name}`, open)
        open = undefined
      } else if (open?.keyword === 'datasource') {
        provider ??= PROVIDER.exec(text)?.[1]
      } else if (open) {
        scanLine(open, text, line)
      }
    }
  }
  return {blocks, ...(provider === undefined ? {} : {provider})}
}

/** The scanned `model` or `view` block named `name`. */
export function modelBlock(spans: Spans, name: string): ScannedBlock | undefined {
  return spans.blocks.get(`model:${name}`) ?? spans.blocks.get(`view:${name}`)
}
