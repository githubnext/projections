---
section: authoring
---

- **A tool run can say what the extractor was doing, and its failure's summary leads with it**. The Rust SDK's tool runners (`Context::run`, `execute`, `execute_reporting` and `run`) take an optional `purpose`, and the .NET SDK's `ToolCommand` a `Purpose`: what the extractor was doing, in your words. When the tool fails, didn't start or wrote too much, the failure's summary starts with it, in either summaries mode and said once: `Building the application failed: npm exited with exit status: 1`. A blank purpose is none. The summary is shared beyond the run's log (a pull request comment, a CI artifact), so you are responsible for the purpose holding no tool output and no secret. The error is still the tool's: in Rust the purpose is its context, so `downcast_ref::<Failure>()` and the like still find it.
