---
section: behavior-changes
---

- **In VS Code's Restricted Mode, Projections runs nothing for the workspace's repository** (#TBD). Projections runs your projections' code as a test runner runs tests, so the extension starts its backend for a workspace folder, or for renderer scenarios, only once you trust the workspace. Until then the Projections view says "Projections runs your projections' code as a test runner runs tests. Trust this workspace to run them." with **Manage Workspace Trust**, a panel that opens says the same, and **Open Artifact…** still opens saved extractions and comparisons, which run nothing. Trusting the workspace starts the backend, and the views and open panels read it. The extension no longer passes the deprecated `--trust` to the CLI, and the Definition view's Renderer row no longer says `needs trust` ([Restricted Mode](packages/integrations/vscode/README.md#restricted-mode)).
