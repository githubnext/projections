---
section: fixes
---

- **`projections explore` no longer proposes `dotnet-di` for a Blazor WebAssembly app** (#PR). A browser-only app (a `Microsoft.NET.Sdk.BlazorWebAssembly` or `Microsoft.NET.Sdk.WebAssembly` project, a `browser-wasm` runtime identifier, or a `Program.cs` that builds a `WebAssemblyHostBuilder`) was proposed because its host builder looked like any other, and running it on the host failed on every revision with `PlatformNotSupportedException`. Like test, fuzzing and benchmark projects, it is no longer proposed.
