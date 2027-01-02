# Epochs

An extractor raises its epoch when it starts reading code too differently for
its old and new output to be compared. Two extractions from different epochs of
one extractor are never compared
([decision 0237](../../.decisions/0237-two-epochs-never-compared.md)): a diff
between them would show changes that aren't in the code and miss changes that
are. A new fact never raises an epoch; [fluency](fluency.md) covers it, fact by
fact, within an epoch.

## In an extraction

`epoch` is a positive integer, from 1 to 2^53 − 1; the engine rejects anything
else (`invalid-epoch`). An extraction without `epoch` is epoch 1, and the
normalized extraction leaves out an `epoch` of 1, so every extraction written
before epochs keeps its digest. Any other epoch is part of the extraction's
[canonical bytes](extractions.md#canonical-bytes).

`producer` is what the extractor says it is: its `name` and `version`, nonblank
strings of at most 256 and 128 characters (`invalid-producer`), as it declares
them. It's part of the canonical bytes too, and informational: nothing decides
whether or how two extractions compare by it.

```json
{
  "protocolVersion": 0,
  "epoch": 2,
  "producer": {"name": "@acme/projections-drizzle", "version": "0.15.0"},
  "schema": "database/v0",
  "entities": [],
  "relationships": []
}
```

## In a comparison

The engine's `pair` checks the epoch last, after the projection, the definition
and its digest agree, since only then are both sides one extractor's. Two epochs
pair as `{"pairing": "epoch", "before": 1, "after": 2}`; see
[comparisons](comparisons.md).

The engine also refuses two epochs wherever a comparison is made or checked: the
default and rules comparators, `validate-comparison`, which checks every
comparator's result, and `vary`, which checks that two runs reproduce each
other. The refusal is `epoch-mismatch`, at `/after/epoch`, and names the side to
extract again with the other's extractor: the one with the lower epoch, the
older reading, since an extractor's epoch only increases.
