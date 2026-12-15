---
section: authoring
---

- **Extend `dotnet-di` with your own dependency injection conventions**. `dotnet-di` is now built from its public library, the `projections-extractor-dotnet-services` crate: the .NET helper reads the facts of your application's service collection (each registration, and each service and implementation type's interfaces, attributes and constructors), and named passes (`registrations`, `implementations`, `dependencies`, `limitations`) draw the extraction from them. A small Rust custom extractor composes a pass of its own on top, for example one that draws the modules your assembly scanning reads from an attribute, or what a factory your own `AddAcme…()` extension method registers depends on, and keeps every service, registration and dependency the built-in draws; see [Extending](packages/extractors/dotnet-di/README.md#extending). The built-in's inputs and extractions are unchanged.
