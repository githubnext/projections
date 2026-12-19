// An extension of effect-di, as a team writes one for its house convention: the shop's services name the store each
// owns in a static `store` on its tag class, and the extraction draws each store and the service that owns it beside
// the built-in's services and registrations. Run it as a custom extractor with `main(withStores)`.
import {
  type Analysis,
  declare,
  defaults,
  EFFECT_DI,
  type EffectStage,
  type Options,
  type Pipeline,
  type Tag,
} from '@githubnext/projections-sdk/extractors/effect-di'

/** A store a service owns. */
export interface StoreData {
  readonly name: string
}

/** The store a tag's class names in its static `store`, if it names one. */
function storeOf({compiler: ts}: Analysis, tag: Tag): string | undefined {
  if (!ts.isClassDeclaration(tag.node)) return undefined
  for (const member of tag.node.members) {
    if (!ts.isPropertyDeclaration(member) || !ts.isIdentifier(member.name) || member.name.text !== 'store') continue
    const isStatic = member.modifiers?.some(modifier => modifier.kind === ts.SyntaxKind.StaticKeyword) ?? false
    if (isStatic && member.initializer && ts.isStringLiteral(member.initializer)) return member.initializer.text
  }
  return undefined
}

/** Draws each store a declared service owns, with an `ownsStore` relationship from the service. */
export const stores: EffectStage = {
  name: 'shop/stores',
  run(context) {
    for (const tag of context.analysis.tags) {
      const name = storeOf(context.analysis, tag)
      if (name === undefined) continue
      const store = `store:${name}`
      context.graph.draw<StoreData>({id: store, kind: 'store', label: name, data: {name}})
      context.graph.connect({kind: 'ownsStore', from: declare(context, tag), to: store})
    }
  },
}

/** The built-in's composition with the shop's convention after its services. */
export const withStores = (options: Options): Pipeline<Analysis> => defaults(options).after(EFFECT_DI.SERVICES, stores)
