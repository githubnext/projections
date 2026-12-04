---
section: fixes
---

- **"N changes" uses the same count everywhere** (#338). Previously, the About popover counted expected variation, the text view dropped renamed items whose values varied within tolerance, and the gallery omitted identity-only changes. All three now show the engine's reviewable change count (content or identity), formatted the same way (`3 changes`, `1 change`, `No changes`). The text view's status breakdown now sums to that count, and its count of unchanged items that varied within tolerance no longer includes renamed ones. The `renderer-scenarios` extractor records each scenario comparison's review in `data.review` for the gallery to display. Hosts forward the review via `ViewSubject.review` (from `ComputedComparison.review`) and `init.review`; views without a review omit the count.
