import {plainProse} from '@githubnext/projections-schemas'
import {
  summaryChange,
  type SummaryFactContext,
  type SummaryFactItem,
  type SummaryNoun,
  type SummaryNouns,
} from '@githubnext/projections-renderer-kit'
import {compatibilityLabels, compatibilityLevels, compatibilityOf, type CompatibilityLevel} from './compatibility.js'
import {estimatorOf, isMcpSurface, mcpKindNamed, mcpSections, totalTokens} from './mcp.js'

const declaration: SummaryNoun = {singular: 'declaration', plural: 'declarations'}

/**
 * The summary bar's words: every exported declaration, whatever its kind, is a declaration, one figure as the list
 * shows them. Containment is the nesting the outline shows, so no relationship is a figure.
 */
export const apiNouns: SummaryNouns = (kind, collection) => {
  if (collection !== 'entities') return false
  // What an MCP server lists is counted as itself: tools, prompts, resources and resource templates.
  const mcp = mcpKindNamed(kind)
  return mcp ? mcpSections[mcp].noun : declaration
}

/** Each compatibility level as the summary bar counts it. */
const levelNouns: Record<CompatibilityLevel, SummaryNoun> = {
  breaking: {singular: 'breaking change', plural: 'breaking changes'},
  unknown: {singular: 'change of unknown compatibility', plural: 'changes of unknown compatibility'},
  additive: {singular: 'additive change', plural: 'additive changes'},
  compatible: {singular: 'compatible change', plural: 'compatible changes'},
}

/**
 * The summary bar's compatibility facts, when the api-compatibility comparator classified the comparison: how many
 * changes break consumers, couldn't be classified, add to the API or keep it compatible, breaking first, each with its
 * level's icon, filtering to its changes, and naming the rules that classified them.
 */
export function apiFacts(context: SummaryFactContext): SummaryFactItem[] {
  return [...tokenFacts(context), ...compatibilityFacts(context)]
}

const tokenNoun: SummaryNoun = {singular: 'estimated token', plural: 'estimated tokens'}

/**
 * An MCP server's estimated tokens: what every definition it lists adds up to, in After (or the one extraction), with
 * how much it grew or shrank, and the estimator in its description.
 */
function tokenFacts({init}: SummaryFactContext): SummaryFactItem[] {
  const before = init.mode === 'comparison' ? init.before : undefined
  const after = init.mode === 'comparison' ? init.after : init.extraction
  if (!isMcpSurface({before: before ?? after, after})) return []
  const estimator = estimatorOf(after.entities[0] ?? before?.entities[0])
  const now = totalTokens(after.entities)
  return [
    {
      type: 'fact',
      id: 'tokens',
      count: now,
      noun: tokenNoun,
      description: `Estimated tokens of every definition the server lists, as a client receives them${estimator ? `, by Projections’ token estimator ${estimator}` : ''}.`,
      ...summaryChange(before && totalTokens(before.entities), now),
    },
  ]
}

function compatibilityFacts({init}: SummaryFactContext): SummaryFactItem[] {
  if (init.mode !== 'comparison') return []
  const compatibility = compatibilityOf(init.comparison.metadata)
  if (!compatibility) return []
  const description = compatibility.rules ? `Rules: ${plainProse(compatibility.rules)}` : undefined
  return compatibilityLevels
    .filter(level => compatibility.counts[level] > 0)
    .map(level => {
      const ids = [...compatibility.changes].filter(([, classified]) => classified.level === level).map(([id]) => id)
      return {
        type: 'fact' as const,
        id: level,
        icon: compatibilityLabels[level].icon,
        count: compatibility.counts[level],
        noun: levelNouns[level],
        ...(ids.length ? {ids} : {}),
        ...(description ? {description} : {}),
      }
    })
}
