---
section: authoring
---

- **Presentation data: fields whose differences are never a change** (#1616, decision 0052). Some `data` only shows facts the item holds elsewhere, such as text formatted from them. A schema now marks such fields in its data rules (`presentation: true`), and an extraction can declare the fields it owns in a new top-level `presentation` list of `{field, kinds?, collection?}`, which counts only when both extractions of a comparison declare the field. A difference in a presentation field on a matched pair is never a change, on both sides or one, and is never listed in `varied`; presentation values are still validated, part of the digest, and compared by rerun checks. A presentation field can't be volatile, and an extraction can't declare a field its schema defines. See [Presentation data](docs/contracts/extractions.md#presentation-data). Older engines reject an extraction that carries `presentation`, so no bundled extractor writes it yet.
