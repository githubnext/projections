---
section: fixes
---

- **A failed .NET build says which project failed and its first error, relative to the project** (#PR). `dotnet-public-api`, `dotnet-di` and `efcore-schema` report a build that fails as a failure report: the project, how many errors, and the first at its file and line, where the reason was a raw MSBuild line with the workspace's absolute paths. When the first error is a name that doesn't exist (`CS0103`, `CS0246`, `CS0234`), it adds that the repository may generate the name before it builds, which a workspace runs only as a prepare step. See [.NET support](packages/extractors/dotnet-support/README.md#a-build-that-fails).
