---
section: fixes
---

- **`nuget-dependencies` in a nested projection handles projects outside its directory** (#2064), with or without a script. A project named in `inputs.projects` with `..` (`../Shared/Shared.csproj`) is restored, where before the restore failed: the projection's default scope reaches that project's directory too. A project reference to one is related to its project by its path in the repository, even when another project has the same name. An assets file in `inputs.assetsPaths` outside the directory that Git ignores is named as ignored rather than as missing. `projections doctor` no longer warns that a definition importing assets files borrows installed dependencies, since it runs no `dotnet`. A reference between imported projects is related by the paths their assets record when the project files aren't in scope, as when the import is scoped to its assets files.
