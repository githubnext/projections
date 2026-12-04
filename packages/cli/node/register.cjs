// Preloaded (`node --require`) into a custom extractor that the runner runs with `node`, so that
// `import {request, result} from '@githubnext/projections-sdk/extractor'` loads the module beside this file, the one this
// Projections ships, with nothing installed. That specifier (and its former name) resolves here, ahead of an installed package, as the
// Python module comes first on PYTHONPATH; every other import resolves as usual. See packages/cli/src/node.rs.
'use strict'
/* eslint-disable @typescript-eslint/no-require-imports -- Node preloads this with --require, before any ES module loads */
const module_ = require('node:module')
const {join} = require('node:path')
const {pathToFileURL} = require('node:url')

// The name before the package was renamed stays an alias, so extractors committed before then, which a
// comparison with an older revision still runs, keep loading.
const specifiers = ['@githubnext/projections-sdk/extractor', '@githubnext/projections/extractor']
const url = pathToFileURL(join(__dirname, 'extractor.mjs')).href

if (typeof module_.registerHooks === 'function') {
  module_.registerHooks({
    resolve: (request, context, nextResolve) => (specifiers.includes(request) ? {url, shortCircuit: true} : nextResolve(request, context)),
  })
} else if (typeof module_.register === 'function' && (!process.permission || process.permission.has('worker'))) {
  // Before Node 22.15, hooks run off the main thread (hooks.mjs), which the permission model allows only with
  // --allow-worker; without it the extractor runs as it would without the runner, and the import resolves as usual.
  module_.register(pathToFileURL(join(__dirname, 'hooks.mjs')), {data: {specifiers, url}})
}
