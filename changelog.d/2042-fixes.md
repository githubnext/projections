---
section: fixes
---

- **`github-actions-jobs` labels a job by its name as the workflow writes it** (#2042). A job `name` that started with the private-use character U+E000 was written into the job's label with that character doubled. It's now written as the workflow has it.
