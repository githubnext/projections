---
section: kit
---

- **A kit renderer can word the kit's fixed words its own way** (#PR). The kit's argument-free words are one catalog, `kitMessages`, each with a stable ID (`KitMessageId`) and its English default: the status words (`status.added`), a table's Change heading (`table.change-heading`), an absent revision's titles (`absent.not-in-revision`), the graph canvas's empty states and more. `MountOptions.messages` replaces any of them, and every ID it leaves out stays English; the kit's components read them with `useKitMessage(id)`, and `statusLabels` is still the English. Words with a count, a name or a noun in them stay English for now: see [Changing the kit's words](docs/guides/renderer-sdk.md#changing-the-kits-words). Refs #1613; thanks to @svg153 for raising it.
