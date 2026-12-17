---
section: renderers
---

- **Architecture cards no longer cut their status short** (#1192). In the diff, a modified card whose body already lists the changed field says only `Modified` in its status band, instead of a reason such as `Field language changed` cut to `Field langua…`. A reason the body doesn't show (`Code changed`, which replaces `Implementation modified`) and a comparator's or definition's own words now widen the card to fit on one line, up to the widest card a long name makes, then wrap between words onto a second line. Words are never cut in the middle. Only text too long for two lines ends with an ellipsis after a whole word, with the full text in the tooltip.
