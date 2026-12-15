// An extension of typescript-public-api, as a team writes one for its house conventions about its public API:
// - generated clients aren't the API: an export declared in a file that says it is generated is never read;
// - the package's barrel (`.`) is where an export is public: a subpath exporting the same declaration doesn't repeat it;
// - release tags, as API Extractor reads them: an `@internal` export or member isn't the API, and a `@beta` export says
//   so in its data.
// Run it as a custom extractor with `main(withConventions)`.
import {
  defaults,
  generatedSource,
  hasTag,
  PASS_EXPORTS,
  PASS_MEMBERS,
  type Api,
  type ApiPass,
  type Export,
  type Options,
  type Passes,
} from '@githubnext/projections-sdk/extractors/typescript-public-api'

/** The release tag a team's prerelease exports carry. */
export const BETA = 'beta'

/** Leaves out the exports declared in generated files, before their declarations are read. */
export const generated: ApiPass = {
  name: 'generated',
  run(flow) {
    flow.analysis.exports = flow.analysis.exports.filter(item => !item.declaration || !generatedSource(item.declaration.getSourceFile()))
  },
}

/** Leaves out a subpath's export of a declaration its package's barrel (`.`) exports too. */
export const barrel: ApiPass = {
  name: 'barrel',
  run(flow) {
    const key = (item: Export) => `${item.entry.pkg.name}\0${item.declaration?.getSourceFile().fileName}\0${item.declaration?.pos}`
    const fromBarrel = new Set(flow.analysis.exports.filter(item => item.entry.subpath === '.' && item.declaration !== undefined).map(key))
    flow.analysis.exports = flow.analysis.exports.filter(item => item.entry.subpath === '.' || !fromBarrel.has(key(item)))
  },
}

/** Leaves out the `@internal` exports, before their declarations are read. */
export const internalExports: ApiPass = {
  name: 'internal-exports',
  run(flow) {
    flow.analysis.exports = flow.analysis.exports.filter(item => !hasTag(item.symbol, 'internal'))
  },
}

/** Leaves out the `@internal` members, and marks each `@beta` export's data with its release. */
export const releaseTags: ApiPass = {
  name: 'release-tags',
  run(flow) {
    const api: Api = flow.analysis
    for (const member of api.members()) if (hasTag(member.symbol, 'internal')) api.remove(member.entity.id)
    for (const {exported, entity} of api.declarations()) {
      if (hasTag(exported.symbol, BETA)) entity.data = {...entity.data, release: BETA}
    }
  },
}

/** The built-in's composition with the team's conventions. */
export const withConventions = (options: Options): Passes<Api> =>
  defaults(options).after(PASS_EXPORTS, generated, barrel, internalExports).after(PASS_MEMBERS, releaseTags)
