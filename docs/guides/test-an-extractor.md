# Test an extractor in TypeScript

This page tests the Turborepo extractor that
[write an extractor in TypeScript](write-an-extractor.md) builds, with fixture
projects, golden files and Node's own test runner. The same tests suit any
extractor written with `@githubnext/projections-sdk`.

`@githubnext/projections-sdk/extractor/testing` runs your `extract` on fixture
directories with Node's own test runner:

- `fixtureRequest(directory, {inputs, trusted})` is the request Projections
  would send for that directory as the revision, its files those under it.
- `isolated(() => extract(request))` runs one extraction with its own record of
  the subject checks, as a fresh process has. Wrap each extraction in a test in
  it.
- `matchGolden(file, value)` compares the value with a committed JSON file. Run
  with `PROJECTIONS_UPDATE_GOLDEN=1` to write or rewrite the files, then review
  the differences before committing them.
- `compose({builtIn, extend})` checks that a pipeline with a team's stages keeps
  every item the default finds unchanged, adds items, and gives the same
  extraction when run again. It returns the IDs it added.

```ts
// test/turbo.test.ts
import assert from 'node:assert/strict'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {compose, fixtureRequest, isolated, matchGolden} from '@githubnext/projections-sdk/extractor/testing'
import {defaults, extract, TURBO, type TurboStage} from '../src/turbo.ts'

const fixture = (name: string) => fileURLToPath(new URL(`fixtures/${name}`, import.meta.url))

test('the shop fixture extracts as its golden file says', async () => {
  const extraction = await isolated(() => extract(fixtureRequest(fixture('shop'), {inputs: {ignore: ['dev']}})))
  matchGolden(fixture('shop.expected.json'), extraction)
})

test('a revision without turbo.json is absent', async () => {
  const extraction = await isolated(() => extract(fixtureRequest(fixture('empty'))))
  assert.equal(extraction.presence, 'absent')
  assert.deepEqual(extraction.missingInputs, ['turbo.json'])
})

test('options are checked before anything is read', async () => {
  await assert.rejects(
    isolated(() => extract(fixtureRequest(fixture('shop'), {inputs: {ignore: 'dev'}}))),
    /inputs\.ignore must be array/u,
  )
})

test('a team stage adds to what the extractor finds and changes none of it', async () => {
  const owners: TurboStage = {
    name: 'shop/owners',
    run(context) {
      context.graph.draw({id: 'team:web', kind: 'team', label: 'web'})
      context.graph.connect({kind: 'owns', from: 'team:web', to: 'task:web#deploy'})
    },
  }
  const shop = () => fixtureRequest(fixture('shop'))
  const {added} = await compose({
    builtIn: () => isolated(() => extract(shop())),
    extend: () => isolated(() => extract(shop(), options => defaults(options).after(TURBO.TASKS, owners))),
  })
  assert.deepEqual(added, ['owns:team:web->task:web#deploy', 'team:web'])
})
```

Put a small, made-up project in each fixture directory
(`test/fixtures/shop/turbo.json`), never a copy of a real one, and keep one
without `turbo.json` for the absent case. Git doesn't keep an empty directory,
so give that one a `.gitkeep`. The `test` script runs only `test/**/*.test.ts`,
so a fixture's own `.ts` files aren't taken for tests. Then:

```sh
PROJECTIONS_UPDATE_GOLDEN=1 npm test   # write the golden files, then review them
npm test
npm run typecheck
```

## Run it by hand

To run the process outside a test while you debug, give it a request on stdin
with the module Projections preloads:

```sh
echo '{"protocolVersion":0,"projection":{"id":"turbo-tasks","definition":{"id":"turbo-tasks","inputs":{}}},"repository":{"root":"'"$PWD"'","mode":"in-place"},"capabilities":{"trusted":true,"network":false}}' \
  | node --require "$(projections __node-require)" tools/turbo-extractor/src/main.ts
```

## See also

- [Write an extractor in TypeScript](write-an-extractor.md), the extractor these
  tests are for.
- [TypeScript extractor SDK API](../reference/typescript-extractor-sdk.md#testing-githubnextprojections-sdkextractortesting),
  every export of `/extractor/testing`.
