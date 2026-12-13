import {isChanged, type ComparisonModel, type IconName, type SummaryFactItem} from '@githubnext/projections-renderer-kit'
import {drawnKindNouns} from './drawn-nouns.js'
import {isIndirect, isRootEntity, membershipKinds, sideOf} from './kinds.js'
import {withDeclaredRanges} from './ranges.js'
import {compareVersions, shownVersionOf, versionBump, type VersionBump} from './versions.js'

const versionBumps: readonly VersionBump[] = ['major', 'minor', 'patch', 'prerelease']
/** A version's move as the facts count it, for one package and for any other count. */
const directionWords: Readonly<Record<'upgraded' | 'downgraded', readonly [string, string]>> = {
  upgraded: ['upgrade', 'upgrades'],
  downgraded: ['downgrade', 'downgrades'],
}
const noun = (singular: string, plural: string) => ({singular, plural})

/**
 * The summary bar's dependency facts, what the kind counts can't say about a comparison, counted from the comparison
 * and each package's versions (or, without one, its declared ranges), each filtering to its packages: packages upgraded and downgraded by the part of the
 * version that moved, in the cards' words (`18 major upgrades`, `1 patch downgrade`), packages whose versions can't
 * be ordered or that changed otherwise, packages renamed, and the changed packages a workspace member or project
 * depends on directly (not only indirectly, see `isIndirect`), in either revision. Packages, workspace members and dependencies added, removed and modified
 * are the bar's kind counts.
 */
export function dependencyFacts(input: ComparisonModel): SummaryFactItem[] {
  if (input.mode !== 'comparison') return []
  const {model} = withDeclaredRanges(input)
  const roots = new Set(model.entities.filter(row => isRootEntity(sideOf(row))).map(row => row.id))
  const direct = new Set<string>()
  for (const row of model.relationships) {
    if (membershipKinds.has(sideOf(row).kind)) continue
    for (const [side, relationship] of [
      ['before', row.before],
      ['after', row.after],
    ] as const) {
      if (!relationship || isIndirect(relationship)) continue
      const from = model.entityRow[side].get(relationship.from),
        to = model.entityRow[side].get(relationship.to)
      if (from && to && roots.has(from) && !roots.has(to)) direct.add(to)
    }
  }
  const groups = new Map<string, {noun: {singular: string; plural: string}; icon?: IconName; ids: string[]}>()
  const add = (key: string, words: readonly [string, string], icon: IconName | undefined, id: string) => {
    const group = groups.get(key) ?? {noun: noun(words[0], words[1]), ...(icon ? {icon} : {}), ids: []}
    group.ids.push(id)
    groups.set(key, group)
  }
  const directIds: string[] = []
  for (const row of model.entities) {
    if (roots.has(row.id) || !isChanged(row)) continue
    if (direct.has(row.id)) directIds.push(row.id)
    if (row.status === 'added' || row.status === 'removed') continue
    if (row.status !== 'modified') {
      add('renamed', ['package renamed', 'packages renamed'], 'renamed', row.id)
      continue
    }
    const before = shownVersionOf(row.before),
      after = shownVersionOf(row.after)
    const direction = before && after && before !== after ? compareVersions(before, after) : 'changed'
    if (direction === 'changed') {
      add('changed', ['package changed otherwise', 'packages changed otherwise'], 'changed', row.id)
      continue
    }
    const bump = versionBump(before!, after!)
    const [one, other] = directionWords[direction]
    add(`${bump ?? 'other'}-${direction}`, bump ? [`${bump} ${one}`, `${bump} ${other}`] : [one, other], direction, row.id)
  }
  const order = [
    ...['upgraded', 'downgraded'].flatMap(direction => [...versionBumps, 'other'].map(bump => `${bump}-${direction}`)),
    'changed',
    'renamed',
  ]
  const facts: SummaryFactItem[] = order.flatMap(key => {
    const group = groups.get(key)
    return group
      ? [
          {
            type: 'fact' as const,
            id: key,
            ...(group.icon ? {icon: group.icon} : {}),
            count: group.ids.length,
            noun: group.noun,
            ids: group.ids,
          },
        ]
      : []
  })
  if (directIds.length) {
    facts.push({
      type: 'fact',
      id: 'direct',
      count: directIds.length,
      noun: noun('direct dependency changed', 'direct dependencies changed'),
      ids: directIds,
    })
  }
  return facts
}

/**
 * The dependency graph's words for the host's summary bar: workspace members are workspaces (a kind whose every item,
 * in either revision, is one), installed packages are packages, every dependency kind is a dependency of its sort
 * (`dev dependency`), a Composer project's `replaces` are replaced projects, and NuGet's `resolved` target memberships
 * aren't counted. Workspaces come first, then packages,
 * then dependencies.
 */
export function dependencyNouns(model: ComparisonModel): Record<string, {singular: string; plural: string} | false> {
  const kinds = new Map<string, boolean>()
  for (const row of model.entities) {
    for (const entity of [row.before, row.after]) {
      if (entity) kinds.set(entity.kind, (kinds.get(entity.kind) ?? true) && entity.data?.workspaceMember === true)
    }
  }
  const nouns: Record<string, {singular: string; plural: string} | false> = {}
  for (const [kind, members] of kinds) if (members) nouns[kind] = drawnKindNouns.workspace
  if (kinds.has('project')) nouns.project = noun('project', 'projects')
  if (kinds.has('target-framework')) nouns['target-framework'] = noun('target framework', 'target frameworks')
  if (kinds.has('target')) nouns.target = noun('target', 'targets')
  if (kinds.has('product')) nouns.product = noun('product', 'products')
  if (kinds.has('project-reference')) nouns['project-reference'] = noun('project reference', 'project references')
  for (const kind of ['package', 'external-package']) {
    if (kinds.has(kind) && (nouns[kind] === undefined || nouns[kind] === false)) nouns[kind] = drawnKindNouns.package
  }
  const dependencyKinds: Record<string, readonly [string, string]> = {
    dependencies: ['dependency', 'dependencies'],
    'depends-on': ['dependency', 'dependencies'],
    'direct-dependency': ['direct dependency', 'direct dependencies'],
    devDependencies: ['dev dependency', 'dev dependencies'],
    peerDependencies: ['peer dependency', 'peer dependencies'],
    optionalDependencies: ['optional dependency', 'optional dependencies'],
  }
  for (const [kind, [singular, plural]] of Object.entries(dependencyKinds)) nouns[kind] = noun(singular, plural)
  // A Swift product's targets.
  nouns.includes = noun('product target', 'product targets')
  // A Composer project standing in for another, which it `replace`s: a split monorepo's root.
  nouns.replaces = noun('replaced project', 'replaced projects')
  for (const kind of membershipKinds) nouns[kind] = false
  return nouns
}
