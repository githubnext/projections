---
section: behaviour-changes
---

- **`projections check` runs `still-controls` by default, and it fails rather than advises** (#1576) (#1488, #1593). A renderer that draws a control in a still image (`--png`, `--apng`, `--frames`, a pull request comment's images) now fails `projections check`, the Inspector's **Run checks** and the Playwright helpers (`checkScenario`, `expectScenarioToPass`, so a scaffolded renderer's `npm test`), where 0.11.0 ran it only when named (`--only still-controls`) and reported it as advice. It finds controls by what they do as well as their markup: an element with a pointer cursor of its own, or a click listener of its own outside an item. It adds about 1% to a check run, under a second on a large document. See the renderer authors' notes below for how to fix a finding.
