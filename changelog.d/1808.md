---
section: kit
---

- **The renderer SDK and kit read exact numbers** (#PR). A number past JavaScript's safe-integer range arrives as `{"exactNumber": "9223372036854775807"}` ([exact numbers](docs/contracts/extractions.md#exact-numbers)). The renderer SDK adds `isExactNumber`, `valueText` (a number's exact text), `numberValue` (its nearest double, for sorting and scales only) and `unescapeReserved` (a real object escaped because it looks like a reserved form, as its document wrote it). The kit's `formatValue`, `valueLiteral`, `formatChange`, `listMembers`, `listChange` and `fieldLines` write an exact number as its bare number, tell it apart from the same digits as a string (`9223372036854775807 → "9223372036854775807"`), and treat it as a leaf, never a field named `exactNumber`. A renderer that reads values itself should show them with `valueText`.
