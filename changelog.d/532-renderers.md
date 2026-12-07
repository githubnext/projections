---
section: renderers
---

- **A GitHub Actions diff on a phone opens on its changes, and side by side on its first job** (#532). Where a workflow's trigger fans out to a column of jobs taller and wider than a phone's view, the view opened at the text floor on the corner of the trigger and the jobs it changed, empty canvas above the trigger, so the diff showed none of its changes, and side by side opened on the trigger half way down, the jobs above it out of view. A diff now opens on the window of the view's size that holds the most of its changes, and either side on its top row of jobs when the trigger is too far down to show with it.
