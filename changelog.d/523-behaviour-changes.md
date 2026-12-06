---
section: behaviour-changes
---

- **`nuget-dependencies` identifies projects by path** (#523). Project, target-framework, package and project-reference entity IDs now start from the project file's path relative to the project examined (`src/App/App.csproj`) instead of its restore project name, and imported assets belong to the project file their recorded `projectPath` ends with. A comparison against an extraction saved by an earlier version shows every NuGet entity as removed and added; extract both sides again. Labels are unchanged unless projects share a name, and moving a project file now shows its packages as removed and added.
