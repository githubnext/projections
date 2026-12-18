import path from 'node:path'
import type * as TypeScript from 'typescript'
import ts from 'typescript'
import {
  code,
  declaredTag,
  detectReleases,
  initialized,
  inputs,
  layerBindings,
  layerTypes,
  loadTypeScript,
  projectFor,
  provision,
  requireEffect,
  selectTypeScript,
  Sites,
  startDirectory,
  type ExtractorContext,
  type Initialized,
  type LayerBinding,
  type Project,
  type Provision,
  type Unresolved,
} from '@githubnext/projections-typescript-support/effect'
import {inTurn} from '../turns.ts'

/** The definition's inputs that effect-di reads. */
export interface Options {
  /** The TypeScript configuration to read, relative to the project; the project's `tsconfig.json` by default. */
  readonly tsconfig?: string | undefined
}

/** The options a definition's inputs give. */
export function effectOptions(context: ExtractorContext): Options {
  const {tsconfig} = inputs(context)
  return typeof tsconfig === 'string' ? {tsconfig} : {}
}

/** A tag the project declares: a service whether or not any Layer provides it. */
export interface Tag {
  /** The service type the tag stands for. */
  readonly service: ts.Type
  /** The identifier Effect keys the service by. */
  readonly key: string
  /** The class or variable declaring the tag. */
  readonly node: ts.Node
  readonly checker: ts.TypeChecker
}

/** Where Effect builds Layers together: a provision (`Effect.provide`) or a named Layer nothing else provides. */
export interface Root {
  /** The `Effect.provide` call, or the named Layer's declaration. */
  readonly node: ts.Node
  readonly checker: ts.TypeChecker
  /** The Layers it builds, read through their composition, in the order Effect reaches them. */
  readonly bindings: readonly LayerBinding[]
  /** Values composed into its Layers that didn't resolve at all. */
  readonly composed: readonly ts.Expression[]
  /** Whether it builds its Layers apart from any its program already built (`{local: true}`). */
  readonly local: boolean
  /** How often it runs, which is how often Effect builds its Layers. */
  readonly runs: Provision
}

/** What effect-di reads from a project once per run, before any stage draws it. */
export interface Analysis {
  /** The project's own TypeScript compiler, which every node, type and checker here comes from. */
  readonly compiler: typeof TypeScript
  readonly project: Project
  /** Each tag the project declares, in source order. */
  readonly tags: readonly Tag[]
  /** Each `Effect.provide` the project writes, in source order. */
  readonly provisions: readonly Root[]
  /** Each named Layer no provision supplies and no other named Layer composes, in source order. */
  readonly layers: readonly Root[]
  /** Where provisions run, to tell how often a site of your own runs. */
  readonly sites: Sites
  /** What the compiler couldn't resolve, reported beside the extraction. */
  readonly unresolved: readonly Unresolved[]
}

interface Found {
  node: ts.Node
  checker: ts.TypeChecker
  bindings: LayerBinding[]
  composed: ts.Expression[]
  local: boolean
}

/** `context` reading the configuration `options` names, which its definition's inputs otherwise give. */
function configured(context: ExtractorContext, options: Options): ExtractorContext {
  if (effectOptions(context).tsconfig === options.tsconfig) return context
  const {tsconfig: _replaced, ...rest} = inputs(context)
  const definition = {
    ...context.input.projection.definition,
    inputs: options.tsconfig === undefined ? rest : {...rest, tsconfig: options.tsconfig},
  }
  return {...context, input: {...context.input, projection: {...context.input.projection, definition}}}
}

/**
 * Read the project's Layer types and recognizable composition sites without loading its application, with the
 * configuration `options` names. Analyses and runs take turns, each with its project's own compiler (`compiler`): use
 * the facts in a stage, and don't start another analysis from one.
 */
export function analyze(context: ExtractorContext, options: Options = effectOptions(context)): Promise<Analysis> {
  return inTurn(() => analyzeNow(configured(context, options), options))
}

async function analyzeNow(context: ExtractorContext, options: Options): Promise<Analysis> {
  const start = startDirectory(context.toolchain, options.tsconfig === undefined ? undefined : path.dirname(options.tsconfig))
  const compiler = loadTypeScript(context.toolchain, start, context.extractor).ts
  selectTypeScript(compiler)
  const project = await projectFor(context)
  requireEffect(project)
  detectReleases(project)
  const sites = new Sites()
  const tags: Tag[] = []
  const declarations: {node: Initialized; checker: ts.TypeChecker}[] = []
  const supplied = new Set<ts.Node>()
  const provided: Found[] = []
  const unresolved: Unresolved[] = []
  for (const {source, checker} of project.sources) {
    if (source.isDeclarationFile) continue
    const visit = (node: ts.Node): void => {
      if (ts.isIdentifier(node)) sites.note(node, checker)
      const tag = declaredTag(checker, node)
      if (tag) tags.push({...tag, checker})
      if (initialized(node) && layerTypes(checker, node.initializer)) declarations.push({node, checker})
      if (ts.isCallExpression(node)) {
        for (const {site, layers, unresolved: values, local} of provision(checker, node)) {
          const {bindings, unresolved: composed} = layerBindings(checker, layers, supplied)
          provided.push({node: site, checker, bindings, composed, local})
          for (const value of values) {
            unresolved.push({node: value, subject: `the value ${code(value.getText())} it provides`, types: []})
          }
        }
      }
      ts.forEachChild(node, visit)
    }
    visit(source)
  }
  // A named Layer can also be an entry point, even when this project never calls Effect.provide on it.
  const groups = declarations.map(({node, checker}) => {
    const references = new Set<ts.Node>()
    const {bindings, unresolved: composed} = layerBindings(checker, [node.initializer], references)
    return {node, checker, bindings, composed, references, local: false}
  })
  const referenced = new Set(groups.flatMap(group => [...group.references]))
  const standalone = groups.filter(group => !supplied.has(group.node) && !referenced.has(group.node))
  // Where a provision runs is read in this order: a function's answer is kept for every later site in it.
  const rooted = (found: Found): Root => ({...found, runs: sites.runs(found.node, found.checker)})
  const provisions = provided.map(rooted)
  const layers = standalone.map(({references: _references, ...found}) => rooted(found))
  for (const root of [...provisions, ...layers]) unresolved.push(...unresolvedIn(root))
  return {compiler, project, tags, provisions, layers, sites, unresolved}
}

/** What a root composes that didn't resolve, and each of its Layers whose services didn't. */
function unresolvedIn(root: Root): Unresolved[] {
  const composed = root.composed.map(value => ({
    node: value,
    subject: `the value ${code(value.getText())} composed into a Layer`,
    types: [],
  }))
  const layers = root.bindings
    .filter(binding => binding.unresolved.length)
    .map(binding => ({
      node: binding.node,
      subject: `the Layer ${code(binding.label)}`,
      types: binding.unresolved.map(type => binding.checker.typeToString(type)),
    }))
  return [...composed, ...layers]
}
