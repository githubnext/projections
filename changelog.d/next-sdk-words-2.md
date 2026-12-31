---
section: authoring
---

- **The Go, .NET and Python extractor SDKs' failures carry their words too** (#1903). As the Rust and Node SDKs' do, a failure report whose summary one of these SDKs wrote itself (how a tool or command it ran ended, a pipeline stage that failed, or that the extractor failed, led by the purpose you gave the tool runner) now also has `words`: the summary as messages of the SDKs' English catalog, with the same IDs and arguments every SDK emits for the same failure, so a viewer can word it in their language. `summary` keeps the same English; a summary you report with `Fail`/`fail()`, or with your messages shared, has no `words`. The catalog gains the messages these SDKs need: a command stopped by a signal's number, a command that timed out, a tool that failed otherwise (`dotnet failed`), and a stage in .NET's words (``The stage `restore` failed``).
