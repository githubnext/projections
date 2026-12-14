---
section: behaviour-changes
---

- **Extractions from Rust extractors that give their own missing inputs can change** (#1055). An extractor written with the Rust SDK (`projections-extractor-sdk`) that sets `missingInputs` itself and also records missing inputs through its context (`input_exists`, `missing_input`, `subject_exists`, `subject_matches`) now keeps its own entries beside the recorded ones, so its saved extractions, and comparisons with ones saved before, may list more missing inputs. No built-in extractor sets `missingInputs` itself, so built-in extractions don't change.
