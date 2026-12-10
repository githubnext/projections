---
section: behaviour-changes
---

- **`typescript-public-api` writes an enum as it is declared** (#736). An exported enum was written as the compiler's type of its object, `ServerFeatureLevel: { AlbumPinning: 4; FeatureLevel: 1; Passkeys: 2; SyncPendingReset: 3; readonly [key: number]: string }`: members in name order, so an appended member showed at the front, and a numeric enum's reverse-map index signature, which the source never writes. It's now `enum ServerFeatureLevel { FeatureLevel = 1, Passkeys = 2, SyncPendingReset = 3, AlbumPinning = 4 }`, with `const` or `declare` when the source has them and members in source order with the values TypeScript gives them. Every exported enum's signature changes once: comparing an extraction made before this release with one made after shows each enum modified, so re-extract both sides.
