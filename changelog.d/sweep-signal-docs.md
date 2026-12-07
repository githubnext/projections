---
section: authoring
---

- **The sweep's signals are documented as the sweep gives them** (#TBD). The setup guide lists every signal (`rare`, `steady`, `unknown`, `partial`, `noisy`, `quiet` and `failed`) with what each means, and a docs check keeps that list in step with the CLI. The setup guide, the agent guides (`projections help agents explore` and `create-projection`), the projections skill, the command reference and the sweep schemas now say that a projection swept on every change that touches its files, in a window of at least 4 changes, is judged however few there were, so one that changed on both of the 2 changes to its files among 20 is `rare`, not `unknown`.
