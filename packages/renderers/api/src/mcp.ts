// An MCP server's surface, as the mcp-server extractor writes it in api/v0: its tools, prompts, resources and resource
// templates, each with the estimated tokens of its definition, its inputs (a tool's), arguments (a prompt's) or
// variables (a template's) as contract parameters, and its documentation.
import type {Entity} from '@githubnext/projections-schemas'
import type {ChangeClassification, ComparisonModel, SummaryNoun} from '@githubnext/projections-renderer-kit'
import type {SubjectIconName} from '@githubnext/projections-renderer-sdk/protocol'

/** The kinds of declaration an MCP server lists, in the order the view's sections show them. */
export const mcpKinds = ['tool', 'prompt', 'resource', 'resource-template'] as const
export type McpKind = (typeof mcpKinds)[number]

/** What `metadata.ecosystem` says of an MCP server's extraction. */
export const mcpEcosystem = 'mcp'

/** One section of the surface: what it holds, the words for its rows and their parameters, and its subject. */
export interface McpSection {
  kind: McpKind
  title: string
  /** The heading of its first column, and the table's accessible name for one row. */
  heading: string
  /** The heading of its parameters' column, for a kind called with parameters by name. */
  parameters?: string
  /** The heading of its address's column (`data.uri` or `data.uriTemplate`), for a resource or template. */
  address?: {label: string; field: 'uri' | 'uriTemplate'}
  icon: SubjectIconName
  noun: SummaryNoun
}

export const mcpSections: Record<McpKind, McpSection> = {
  tool: {kind: 'tool', title: 'Tools', heading: 'Tool', parameters: 'Inputs', icon: 'command', noun: {singular: 'tool', plural: 'tools'}},
  prompt: {
    kind: 'prompt',
    title: 'Prompts',
    heading: 'Prompt',
    parameters: 'Arguments',
    icon: 'page',
    noun: {singular: 'prompt', plural: 'prompts'},
  },
  resource: {
    kind: 'resource',
    title: 'Resources',
    heading: 'Resource',
    address: {label: 'URI', field: 'uri'},
    icon: 'file',
    noun: {singular: 'resource', plural: 'resources'},
  },
  'resource-template': {
    kind: 'resource-template',
    title: 'Resource templates',
    heading: 'Template',
    address: {label: 'URI template', field: 'uriTemplate'},
    icon: 'schema',
    noun: {singular: 'resource template', plural: 'resource templates'},
  },
}

const isMcpKind = (kind: string): kind is McpKind => (mcpKinds as readonly string[]).includes(kind)

export const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/** Whether an extraction is an MCP server's: its metadata says so. */
function declaresMcp(extraction: {metadata?: unknown}): boolean {
  return isRecord(extraction.metadata) && extraction.metadata.ecosystem === mcpEcosystem
}

/**
 * Whether the view presents an MCP server's surface: either revision's metadata says it is one, or every declaration
 * of both is a tool, prompt, resource or resource template.
 */
export function isMcpSurface(model: Pick<ComparisonModel, 'before' | 'after'>): boolean {
  if (declaresMcp(model.before) || declaresMcp(model.after)) return true
  const entities = [...model.before.entities, ...model.after.entities]
  return entities.length > 0 && entities.every(entity => isMcpKind(entity.kind))
}

/** The kind of declaration an MCP server lists that `kind` names, or none. */
export const mcpKindNamed = (kind: string): McpKind | undefined => (isMcpKind(kind) ? kind : undefined)

/** The kind of section a declaration is in, or none for a declaration an MCP server doesn't list. */
export const mcpKindOf = (entity: Entity | undefined): McpKind | undefined => (entity ? mcpKindNamed(entity.kind) : undefined)

export const text = (value: unknown): string | undefined => (typeof value === 'string' && value !== '' ? value : undefined)

/** A declaration's estimated tokens, when its extraction records them. */
export function tokensOf(entity: Entity | undefined): number | undefined {
  const tokens = entity?.data?.tokens
  return isRecord(tokens) && typeof tokens.estimate === 'number' ? tokens.estimate : undefined
}

/** The estimator a declaration's tokens were estimated with: `1 (typical)`, or none. */
export function estimatorOf(entity: Entity | undefined): string | undefined {
  const tokens = entity?.data?.tokens
  if (!isRecord(tokens)) return undefined
  const estimator = text(tokens.estimator)
  if (!estimator) return undefined
  const family = text(tokens.family)
  return family ? `${estimator} (${family})` : estimator
}

/** The sum of the estimated tokens of `entities`. */
export const totalTokens = (entities: readonly Entity[]): number => entities.reduce((sum, entity) => sum + (tokensOf(entity) ?? 0), 0)

export const descriptionOf = (entity: Entity | undefined): string | undefined => text(entity?.data?.description)

/** A resource's or template's MIME type. */
export const mimeTypeOf = (entity: Entity | undefined): string | undefined => text(entity?.data?.mimeType)

/** A declaration's `data` field that is text, such as a resource's URI. */
export const textField = (entity: Entity | undefined, field: string): string | undefined => text(entity?.data?.[field])

/** One parameter of a declaration: a tool's input, a prompt's argument or a template's variable. */
export interface McpParameter {
  name: string
  type: string
  optional: boolean
  /** Its default as JSON, if it has one. */
  default?: string | undefined
  /** Its constraints, each `keyword: value` (`maximum: 50`). */
  constraints: string[]
}

/** A declaration's parameters, from its contract's first signature. */
export function parametersOf(entity: Entity | undefined): McpParameter[] {
  const contract = entity?.data?.contract
  const signature = isRecord(contract) && Array.isArray(contract.signatures) ? contract.signatures[0] : undefined
  if (!isRecord(signature) || !Array.isArray(signature.parameters)) return []
  return signature.parameters.flatMap(parameter => {
    if (!isRecord(parameter) || typeof parameter.name !== 'string') return []
    const type = isRecord(parameter.type) ? (text(parameter.type.text) ?? 'any') : 'any'
    const constraints = Array.isArray(parameter.attributes)
      ? parameter.attributes.filter((item): item is string => typeof item === 'string')
      : []
    return [{name: parameter.name, type, optional: parameter.optional === true, default: text(parameter.default), constraints}]
  })
}

/** A parameter as the view writes it, with its default and constraints: `limit?: integer = 10 (minimum: 1, maximum: 50)`. */
export function parameterText(parameter: McpParameter): string {
  const declared = `${parameter.name}${parameter.optional ? '?' : ''}: ${parameter.type}`
  const defaulted = parameter.default === undefined ? declared : `${declared} = ${parameter.default}`
  return parameter.constraints.length ? `${defaulted} (${parameter.constraints.join(', ')})` : defaulted
}

/** One item of a list that may have changed: its text now (or, removed, its last), its text before, and its change. */
export interface ChangedItem {
  key: string
  label: string
  was?: string | undefined
  change?: ChangeClassification | undefined
}

/**
 * A declaration's parameters across a change, by name: each kept one as it is now (with what it was, when it changed),
 * each added one, and each removed one after them.
 */
export function parameterChanges(before: Entity | undefined, after: Entity | undefined): ChangedItem[] {
  const olds = parametersOf(before)
  const news = parametersOf(after)
  const kept = news.map((parameter): ChangedItem => {
    const old = olds.find(candidate => candidate.name === parameter.name)
    const label = parameterText(parameter)
    if (!old) return {key: parameter.name, label, change: 'added'}
    const was = parameterText(old)
    return was === label ? {key: parameter.name, label} : {key: parameter.name, label, was, change: 'modified'}
  })
  const removed = olds
    .filter(old => !news.some(parameter => parameter.name === old.name))
    .map((old): ChangedItem => ({key: old.name, label: parameterText(old), change: 'removed'}))
  return [...kept, ...removed]
}

/**
 * The parameter changes one held pane shows: only the parameters its own revision has (`side`), each with its change,
 * so Before never lists an input added later and After never one removed.
 */
export function paneParameterChanges(before: Entity | undefined, after: Entity | undefined, side: 'before' | 'after'): ChangedItem[] {
  const absent = side === 'before' ? 'added' : 'removed'
  return parameterChanges(before, after).filter(item => item.change !== absent)
}
