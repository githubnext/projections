---
section: fixes
---

- **A group nested in a selectable group keeps the outer group's ring whole.** A kit `Group` directly in another's body (a chart's components in a chart) was a positioned box at the outer group's edge, so it painted over the outer group's hover and selection ring, and the `rings` check failed it. It now sits under the outer group's paint.
- **A card's title and a changed value break only between words.** `EntityCard`'s text title and `ValueChange` and `ValueText`'s text values now wrap as `BreakableText` does: after a space or one of `, . _ / - :`, before a capital inside a camelCase name or a bracket that opens arguments, and a word too long for the line ends in an ellipsis. A long code name (`MutatingWebhookConfiguration`, `.Values.serviceMonitor.enabled`) broke anywhere and failed the `text-breaks` check.
- **A value list's items break only between words, and a separator stays with its item.** `ValueList` drew its comma or dot after each item in CSS, which could wrap onto a line of its own after a long item; it is now drawn in the item and kept on the item's last line. Text items wrap as `BreakableText` does, as code items already did. The `text-breaks` check now reads `ValueList` items, separators included, so a separator alone on a line fails it.
