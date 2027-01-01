---
section: behavior-changes
---

- **The Copilot canvas, `projections mcp`, the viewer and the Inspector no longer talk about trust** (#0000). Projections runs a repository's projections as a test runner runs its tests, and whether to run them is the host's choice. The Copilot app canvas follows the app's own repository trust and no longer asks you to restart the viewer with `projections view --trust`. `projections mcp` runs the repository's projections without `--trust`, which it ignores, and the projections skill that `projections init` writes and the agent guides in `docs/agents` no longer tell agents to pass it. The Inspector and the viewer drop the **Needs trust** status, the trust prompt and the status bar's trust item, and in VS Code a projection's row no longer says `needs trust`. The deprecated `requiresTrust` and `rendererRequiresTrust` fields stay readable, always `false`.
