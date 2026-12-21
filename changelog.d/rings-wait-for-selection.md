---
section: fixes
---

- **The "Rings on the item's own edge" check no longer fails at random on a busy machine** (#1438). The host's selection reaches a renderer on its own channel, and on a loaded machine it can arrive after the frames the check waited for. The check then measured an item before its selection ring was drawn ("shows no selected ring"), or while the SDK's brief selection pulse was starting ("the line … is outlined"). It now waits until the selection has arrived and been drawn before it measures.
