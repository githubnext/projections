---
section: behaviour-changes
---

- **A built-in composed by a Starlark script reads what the built-in reads** (#2142). A scripted definition now takes the scope its built-in's inputs imply, such as the document `openapi-spec` names or the assets files a `nuget-dependencies` import names, unless it sets `execution.scope`. Before, it read the whole projection, so adding a script that changed nothing could still change what an extraction drew: a NuGet import found a tracked `.csproj` and renamed every project and package. A script whose stages read files the inputs don't name now fails as out of scope; list those files in the definition's `execution.scope`. See [decision 0127](.decisions/0127-a-scripted-built-in-reads-what-the-built-in-reads.md).
