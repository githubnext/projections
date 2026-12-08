---
section: fixes
---

- **`adopt` says when a projection failed on some changes, rather than that it showed no change** (#PR). When some of a projection's swept changes failed and none of the rest changed, `adopt` said it "showed no change in" them and bookmarked nothing, though the same sweep reported its signal as `partial`, so a toolchain problem (such as a .NET SDK that `global.json` names but isn't installed) read as a quiet projection. It now says how many it failed on, with the first failure's reason, and that its signal is partial: `efcore-schema has no bookmarks: it failed on 10 of the 20 changes sampled … (A compatible .NET SDK was not found …), so its signal is partial; it showed no change on the other 10`.
