---
section: fixes
---

- **A long name in a kit `Fields` list no longer pushes its value out of the card** (#field-keys). The names' column took a name's full width on one line, so in a card about 250px wide a data key as long as an API's (`client_secret_expires_at`) left its value a sliver, cut at the card's edge, and the `diff-clipping` check failed the starter renderer `projections init --renderer custom` scaffolds ("dd's text "always" runs 28.8px past its right edge"). The names now take a column at most half the list's width and wrap between their words, so every value keeps at least the other half.
