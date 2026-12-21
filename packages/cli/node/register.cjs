// Preloaded (`node --require`) into a custom extractor that the runner runs with `node`, so that
// `import {request, result} from '@githubnext/projections-sdk/extractor'` works with nothing installed. The SDK the
// extractor's project installed (and its lockfile pins) always wins: the resolve hook asks Node first, and only when
// the project has no such package does that specifier (and its former name) load the module beside this file, the one
// this Projections ships, through fallback.mjs, which says that it did. An installed package that fails to resolve,
// such as one whose entry point isn't built, fails as it would without the runner. Every other import resolves as
// usual. See packages/cli/src/node.rs.
'use strict'
/* eslint-disable @typescript-eslint/no-require-imports -- Node preloads this with --require, before any ES module loads */
const module_ = require('node:module')
const {join} = require('node:path')
const {pathToFileURL} = require('node:url')

// The name before the package was renamed stays an alias, so extractors committed before then, which a
// comparison with an older revision still runs, keep loading.
const specifiers = ['@githubnext/projections-sdk/extractor', '@githubnext/projections/extractor']
const url = pathToFileURL(join(__dirname, 'fallback.mjs')).href
// What `import` and `require` throw when nothing resolves.
const missing = ['ERR_MODULE_NOT_FOUND', 'MODULE_NOT_FOUND']

/** Whether `request` failed with `error` because its package isn't installed at all, not because it is broken. */
function absent(error, request, context, nextResolve) {
  if (!missing.includes(error?.code)) return false
  try {
    nextResolve(`${request.slice(0, request.lastIndexOf('/'))}/package.json`, context)
  } catch (probe) {
    // A package that doesn't export its package.json is still installed.
    return missing.includes(probe?.code)
  }
  return false
}

if (typeof module_.registerHooks === 'function') {
  module_.registerHooks({
    resolve: (request, context, nextResolve) => {
      if (!specifiers.includes(request)) return nextResolve(request, context)
      try {
        return nextResolve(request, context)
      } catch (error) {
        if (absent(error, request, context, nextResolve)) return {url, shortCircuit: true}
        throw error
      }
    },
  })
} else if (typeof module_.register === 'function' && (!process.permission || process.permission.has('worker'))) {
  // Before Node 22.15, hooks run off the main thread (hooks.mjs), which the permission model allows only with
  // --allow-worker; without it the extractor runs as it would without the runner, and the import resolves as usual.
  module_.register(pathToFileURL(join(__dirname, 'hooks.mjs')), {data: {specifiers, url, missing}})
}
