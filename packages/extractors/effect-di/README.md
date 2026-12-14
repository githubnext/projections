---
description: Static extraction of Effect service wiring and Layers.
---

# Effect dependency injection extractor

The native wrapper registers `effect-di` and runs the bundled TypeScript helper.
The helper uses the application's installed compiler and Effect declarations to
produce `architecture/v0` with the `dependency-injection/v0` vocabulary. It
reads Effect 3 and Effect 4, choosing the rules for each project from the major
of the `effect` package that project resolves.

See the [extractor guide](../../../docs/builtins/extractors/effect-di.md) for
supported wiring, setup, and static-analysis boundaries.

## Extending

effect-di is built from its public, typed library,
`@githubnext/projections-sdk/extractors/effect-di`, which composes named passes
with the SDK's
[pass primitives](../../sdk/README.md#composing-extractor-libraries). The
built-in is `defaults()` run over `analyze()`: its entry,
[`src/effect.ts`](src/effect.ts), which the TypeScript helper runs, imports only
that library. A team composes its own convention on top in a custom extractor,
without forking or patching the built-in.

- **Facts.** `analyze(context)` reads the project once with its own compiler
  (`analysis.compiler`): the tags it declares (`analysis.tags`), each
  `Effect.provide` (`analysis.provisions`) and each named Layer nothing else
  provides (`analysis.layers`), with the Layers each builds and how often it
  runs.
- **Passes.** `defaults(options)` is `services` (`PASS_SERVICES`), then
  `provisions` (`PASS_PROVISIONS`), then `layers` (`PASS_LAYERS`). Put a pass of
  your own before or after one of them, or replace or remove one, with `before`,
  `after`, `replace` and `without`.
- **Helpers.** `declare(flow, tag)` and `service(flow, checker, type, site)`
  return a service's ID, drawing it the first time; `register(flow, root)` draws
  what a root builds.
- **Identity.** The built-in's IDs start with `service:` (registrations are
  under their service) and `implementation:`. Draw your items in a namespace of
  your own with `flow.graph.draw`; the library rejects the built-in's.

Here the shop's services name the store each owns in a static `store` on the tag
class, and the extension draws each store beside the built-in's items:

```ts
import {declare, defaults, main, PASS_SERVICES, type EffectPass} from '@githubnext/projections-sdk/extractors/effect-di'

const stores: EffectPass = {
  name: 'stores',
  run(flow) {
    const ts = flow.analysis.compiler
    for (const tag of flow.analysis.tags) {
      if (!ts.isClassDeclaration(tag.node)) continue
      const member = tag.node.members.find(item => ts.isPropertyDeclaration(item) && item.name.getText() === 'store')
      const name = member && ts.isPropertyDeclaration(member) && member.initializer
      if (!name || !ts.isStringLiteral(name)) continue
      flow.graph.draw({id: `store:${name.text}`, kind: 'store', label: name.text, data: {name: name.text}})
      flow.graph.connect({kind: 'ownsStore', from: declare(flow, tag), to: `store:${name.text}`})
    }
  },
}

await main(options => defaults(options).after(PASS_SERVICES, stores))
```

Declare the script and its sources as a custom extractor run with `node`, with
the SDK and `typescript` installed. Like the built-in, `main` returns an empty,
absent extraction when a declared `inputs.tsconfig` is missing from the examined
revision, so comparisons can add or remove a project. Invalid configuration that
is present remains a failure. Failure reports keep the underlying reason as a
bounded, one-line summary and preserve its located diagnostic; pass context and
the complete explanation go to stderr.

Its extraction keeps every item effect-di draws and adds `store:orders` with
`ownsStore` from `service:shop%2FOrders`.
[`stores.ts`](../../sdk/test/effect-di/stores.ts) is a fuller version, and
[`effect-di.test.ts`](../../sdk/test/effect-di.test.ts) checks it with the
conformance harness: it keeps the built-in's extraction and adds only its own
items.
