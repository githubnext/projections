# Estimate tokens

How big a prompt, a tool definition or a skill is, in tokens, is often what a
reviewer wants to see and a rule wants to hold. Projections estimates it without
a tokenizer: an estimate, and the range the real count is expected to fall in,
for a family of tokenizers. The estimates are within a few percent for prose,
code and structured data, and within 10% for other languages and emoji; the
[design record](../design/token-estimates.md#results) has the measurements.

## Name a version

Every estimator is a version, and a version never changes, so an estimate made
with version `1` is the same with every release. A definition names the version
its extractor estimates with, and optionally a family:

```json
{
  "id": "prompts",
  "extractor": {"command": ["node", "tools/prompts.mjs"], "access": "files"},
  "renderer": "graph",
  "tokens": {"estimator": "1", "family": "claude"}
}
```

The families are `typical` (the default: any current model, with a range wide
enough for all of them), `o200k` and `cl100k` (OpenAI), `claude` and `gemini`.
`projections init` writes the newest version into the definitions it creates for
a custom extractor.

## Estimate in an extractor

Every extractor SDK estimates with the definition's version:

```js
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {request, result} from '@githubnext/projections-sdk/extractor'

const text = readFileSync(join(request.root, 'prompts/system.md'), 'utf8')
const tokens = request.estimateTokens(text)
// {estimate: 1234, low: 1130, high: 1360, estimator: '1', family: 'claude'}
result({entities: [{id: 'prompt:system', kind: 'prompt', label: 'System prompt', data: {tokens}}]})
```

Python has `request.estimate_tokens(text)`, Rust
`cx.estimate_tokens(text, None)` and Go `request.EstimateTokens(text, "")`. Each
also estimates with a version named in place
(`estimateTokens(text, {estimator: '1'})`), but none picks one for you: a
definition without `tokens` is an error that says what to add.

Keep the whole estimate, with its `estimator` and `family`, in the extraction.
Because the version is pinned, the same text always gives the same estimate, so
the count needs no tolerance and changes only when the text does.

## Upgrade

A newer version is a recalibration: better estimates, different numbers. To move
to it, change `tokens.estimator` in the definition. The comparison of that
change shows the definition changed beside every estimate it moved, so nobody
mistakes the new numbers for changes to the text.
