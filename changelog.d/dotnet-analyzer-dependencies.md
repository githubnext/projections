---
section: fixes
---

- **`dotnet-public-api` runs source generators whose dependencies are in another analyzer directory, such as Vogen's** (#PR). Every project that used Vogen failed with CS8785, because its generator couldn't load `Vogen.SharedTypes.dll` from the package's other analyzer directory. Generators now find a dependency among the build's analyzer references, as the compiler does.
- **A sweep says why an extraction failed rather than where** (#PR). When an extractor's standard error ended with a stack trace, as a .NET helper's does, the sweep summary showed the last stack frame. It now shows the last line before the trace.
