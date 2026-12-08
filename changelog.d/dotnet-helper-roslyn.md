---
section: fixes
---

- **`dotnet-di` and `efcore-schema` extract applications whose startup reads the types of every loaded assembly** (#PR). Once the application loaded into its own load context (#663), an application that registers services by scanning every loaded assembly, and that carries an assembly the runtime does not provide, such as Microsoft.CodeAnalysis, failed on every revision with a `ReflectionTypeLoadException`. The scan reached the helper's own assembly, whose types reference Roslyn, and the helper's context no longer resolved the application's assemblies. An assembly that only the application provides now loads from the application for the helper's context too, while the application's newer copies of runtime assemblies still win.
