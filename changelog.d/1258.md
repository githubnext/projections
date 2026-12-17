---
section: viewer
---

- **Notices above the stage can be dismissed into About this projection** (#dismissible-notices). Each notice band (the attribution lead, the renderer notice and the informational notices) has a close button; a dismissed band moves to the end of About this projection, the stage gets its height back and focus moves to About this projection. The CLI viewer, the Inspector and the Copilot canvas remember a dismissal per repository and projection, by the notice's kind, so the same notice about another commit or file stays dismissed; an `--html` page and a pull request artifact remember it while the page is open. A pull request artifact keeps the "Compared saved extractions…" notice, which names the base and head the pull request already names, in About this projection from the start. Hosts get the same with `ProjectionView`'s `noticeMemory` and `aboutNotices`, and `useDismissedNotices`, `shelveNotices` and `noticeKind` for their own notice UI.
