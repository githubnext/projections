---
section: fixes
---

- **"N changes" means one thing everywhere** (#PR). The About popover counted every change the comparison lists, expected variation included; the text view left out a renamed item whose values varied within tolerance; and the gallery left out identity-only changes. All three now show the engine's review of the comparison: its reviewable changes (content or identity), worded alike (`3 changes`, `1 change`, `No changes`). The text view's breakdown by status adds up to that count, and of its unchanged items it says how many varied within tolerance without counting a renamed one. The `renderer-scenarios` extractor records each scenario comparison's review (`data.review`), which the gallery shows. Hosts pass the review on as `ViewSubject.review` (from `ComputedComparison.review`) and `init.review`; a view without one shows no count.
