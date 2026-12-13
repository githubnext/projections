---
description: "Estimates how many tokens a language model counts in a text, without shipping a tokenizer"
icon: gauge
---

# Token estimates

Estimates the tokens a language model counts in a text, with an honest range,
for any of several tokenizer families, from a small weight table rather than a
tokenizer's megabytes of vocabulary:

```rust
let estimate = projections_tokens::estimate("How many tokens is this?", "1", Some("claude"))?;
println!("{} ({}–{})", estimate.estimate, estimate.low, estimate.high);
```

Every estimator is a version, and a version never changes: `"1"` above names
[`weights/1.json`](weights/1.json), whose estimates are the same in every
release. A recalibration is a new version beside the old ones; `latest()` names
the newest.

The text is split the way byte-pair tokenizers split it before they look
anything up, and each piece costs what pieces of its class and length cost on
average, per family. This crate is the reference implementation;
[`token-estimates.json`](../schemas/fixtures/token-estimates.json) holds its
answers to shared cases. How it works, the families and how well each fits:
[token estimates](../../docs/design/token-estimates.md).
