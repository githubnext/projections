---
description: "The built-in renderers' browser suites and gallery"
---

# Renderer harness

`@githubnext/projections-renderer-harness` (private) runs the built-in
renderers' browser suites and the renderer gallery. Both use the fixtures
workbench of `@githubnext/projections-renderer-testing`
(`projections serve --stdio --fixtures` behind a loopback page) over every
`packages/renderers/<package>/scenarios.json`, serving every built bundle in
`packages/renderers/*` (any package with `"projections": {"renderer": …}`;
unbuilt ones fall back to the Inspector's copies with a warning). Suites drive
its stage page through `@githubnext/projections-renderer-testing`, so renderers
run in the real host frame (`RendererFrame`: sandboxed, opaque origin, renderer
content security policy, flow-controlled progress).

The harness keeps no page of its own: the testing package's stage is the same
one the Inspector's checks and third-party renderer tests use, so there is one
host page to maintain and the built-in renderers are tested exactly the way
authors test theirs.

## Gallery

```sh
npm run gallery -w @githubnext/projections-renderer-harness            # prints the gallery URL
npm run gallery -w @githubnext/projections-renderer-harness -- --port 4400
```

The gallery is the fixtures workbench over every built-in scenario: the real
host view with every comparison mode, light and dark, viewport presets, live
reload when a bundle is rebuilt or a scenario changes, and the **Checks** panel.
`?scenario=<package>/<id>` opens one scenario; add `&mode=side-by-side` or
`&mode=swipe` to start in that mode. Build the workspace first
(`npm run build`): it needs `packages/cli/dist/projections`.

Add scenarios to `packages/renderers/<package>/scenarios.json` (see
[the format](../../../docs/contracts/scenarios.md)). A scenario can name a
custom comparator file, for example
`examples/comparators/priority-order/priority-order.comparator.yaml`, to show
that a renderer follows a comparator's own order.

## What fits a stage

`browser/opens-across.spec.ts` pins how wide a stage each scenario opens across
without anything scrolling sideways: the gallery's stage at a 1280 px window
(588 px), at a 1440 px window (748 px), or a desktop frame (1280 px). A scenario
not listed in its `opensAcrossFrom` must fit the narrowest stage. The list is a
ratchet: lower an entry when its scenario comes to fit a narrower stage, and
never raise one to let a change pass.

## Visual baseline

`npm run tools -- visual-diff` shows whether a change draws anything
differently. It checks out the base revision (the merge base with the upstream
or default branch, or `--base <ref>`) in `.data/visual-diff/base`, builds its
renderers, and draws every scenario of both revisions with `scripts/visual.mjs`:
the diff, the animation at progress 0, 0.5 and 1 and both held panes (for the
modes each renderer declares), at 1280 and 390 px, in light and dark. It then
compares the PNGs byte for byte. Each frame that differs gets a diff image in
the run's `diffs` directory under `.data/visual-diff`, its changed pixels in
magenta. A scenario that draws anything differently, or fails to draw, is drawn
again on both sides, and only what differs again is reported: `rechecked` lists
those scenarios, so a flaky frame is visible without failing the run. Both sides
are drawn by this checkout's CLI, Inspector and stage, with the revision's own
bundles served as the built-in renderers (so the gallery's nested examples are
the revision's too): only the renderers, the kit and the scenarios can differ. A
bundle without its page or manifest stops the run rather than being drawn by a
stand-in, and a filter that matches nothing is an error. Frames whose bytes
differ by no more than two levels in any channel (Chromium's raster varies that
much where it composites the gallery's nested frames) are listed as `noisy` and
count as unchanged. So is a frame whose only changed pixels are the anti-aliased
rounded corners of its nested frames, where the clip varies up to four levels
from one browser launch to the next even though each run draws it the same every
time: `scripts/nested-corners.mjs` is that rule. The capture records each
rounded nested frame's box (`nestedFrames` in its manifest), and the rule
applies only when both sides recorded the same boxes. A refactor meant to draw
nothing differently should report no changed, added or removed frames.

`--filter database/` draws one renderer's scenarios, and `--no-build` draws what
is already built. The script runs on its own too:

```sh
node packages/renderers/harness/scripts/visual.mjs capture --out /tmp/a --filter graph/
node packages/renderers/harness/scripts/visual.mjs compare /tmp/a /tmp/b --out /tmp/diffs
```

## Writing a suite

Put Playwright specs in `packages/renderers/<package>/browser/*.spec.ts`. The
harness config finds them; nothing in the harness needs editing. Don't add the
harness to the renderer package's dependencies: the Inspector depends on the
renderer packages, so that would be a workspace cycle. The import resolves
through the workspace's hoisted `node_modules`.

```ts
import {expect, test} from '@playwright/test'
import {extraction, openRenderer, samples} from '@githubnext/projections-renderer-harness/playwright'

test('tables never overlap while scrubbing', async ({page}) => {
  const renderer = await openRenderer(page, {renderer: 'database', before, after, progress: 0})
  await renderer.scrub(samples(40, {roundTrip: true}), async progress => {
    const boxes = await renderer.frame.locator('[data-entity-id]').evaluateAll(/* … */)
    // invariants at this exact painted frame
  })
})
```

- `openRenderer(page, request)` is `openStage` from the testing package against
  the harness's Inspector, with comparisons computed by the native default
  comparator (`comparatorOptions` passes default comparator options,
  `comparison` supplies your own). See the testing package for the handle
  (`frame`, `seek`, `scrub`, `select`, `hover`, `setOptions`, `action`,
  `setEnvironment`, `setWidth`, `measure`, `state`).
- `compare(before, after, options?)` and
  `extraction(schema, entities, relationships?, metadata?)` help set up specs.
  `compareWithComparator(before, after, rules, options?)` runs a comparator file
  the way hosts do; `priorityOrderRules` is the example
  `examples/comparators/priority-order`.
- `harnessInspector()` is the running Inspector, for the testing package's other
  helpers such as `checkScenario`.

## Running

Build the workspace first (`npm run build`), then:

```sh
npm run test:browser -w @githubnext/projections-renderer-harness            # every suite, 4 projects
npm run test:browser -w @githubnext/projections-renderer-harness -- database/ --project chromium-desktop
```

Projects: Chromium and WebKit, desktop and mobile. Every run starts its own
Inspector on an OS-assigned loopback port. On Apple silicon, WebKit retries a
failed test once for its WebAssembly tier-up bug, and the job summary lists each
test that passed only on that retry; a test that timed out first still fails the
run (`webkit-wasm` in the testing package). The harness's own suites check that
every scenario opens in the gallery without renderer errors
(`browser/gallery.spec.ts`), that every scenario passes the built-in checks
(`browser/checks.spec.ts`, Chromium desktop; known renderer issues are listed
there with their cause and must keep failing until fixed), that hover and
selection stay inside their unit for every scenario
(`browser/affordances.spec.ts`), and that compact scenarios open in full without
scrolling in a 1056 × 520 stage, the size of a carousel slide
(`browser/short-stage.spec.ts`; add a scenario there when it should fit).
