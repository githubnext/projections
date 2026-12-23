---
section: fixes
---

- **`ValueChange` no longer hides changed characters inside a long run of code** (#PR). A run with no space or separator to break at, such as `www|mobile)\.)?(?:` in a regular expression, was set whole and cut with an ellipsis where its line was too narrow, so part of the change could go missing while `projections check` passed. `ValueChange` and `ValueText` now break such a run at its punctuation instead. Only a run of letters or digits longer than the whole line, which no line may break inside, is still cut. The `wrap-before-cut` check now reports a changed value (`data-projections-changed-value`) cut with CSS wherever it could have broken, even inside one word.
