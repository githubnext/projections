---
section: renderers
---

- **A GitHub Actions workflow runs top to bottom where left to right wouldn't fit across** (#PR). Since 0.3.4 the renderer has drawn a workflow left to right, as github.com draws a run, whatever the stage's width, so a short workflow on a narrow stage (a three-column delivery pipeline in a 748 px stage, or any workflow on a phone) and a long chain of jobs on a desktop opened at the text floor with columns past the stage's edge, the trigger cut off at the left. It still runs left to right wherever every column fits across at a readable size, and now runs top to bottom, a row per stage of `needs` with arrows flowing down, wherever only that fits; where neither fits, it takes the narrower way. Both sides of a comparison (side by side, or the steps of a progress) run the way its diff does, and the direction follows the stage as it resizes. `--png` images of long chains are now drawn top to bottom at 1280 px rather than widened.
