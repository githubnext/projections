import assert from 'node:assert/strict'
import {test} from 'node:test'
import {forbiddenFeatures} from './serde-json-features.mjs'

const tree = `serde_json v1.0.157
├── serde_json feature "arbitrary_precision"
│   └── starlark v0.14.3
│       └── starlark feature "default"
│           └── projections-extractor-openapi v0.11.0 (/repo/packages/extractors/openapi)
├── serde_json feature "default"
│   ├── projections-cli v0.11.0 (/repo/packages/cli)
│   └── projections-engine v0.11.0 (/repo/packages/engine)
└── serde_json feature "float_roundtrip"
    └── projections-cli v0.11.0 (/repo/packages/cli)
`

test('a forbidden serde_json feature is found, with the crate that turns it on', () => {
  assert.deepEqual(
    forbiddenFeatures(tree).map(({feature, enabledBy}) => ({feature, enabledBy})),
    [{feature: 'arbitrary_precision', enabledBy: 'starlark v0.14.3'}],
  )
})

test('features nothing forbids pass, as does a tree without serde_json features', () => {
  assert.deepEqual(forbiddenFeatures(tree, {preserve_order: 'example'}), [])
  assert.deepEqual(forbiddenFeatures('serde_json v1.0.157\n'), [])
})
