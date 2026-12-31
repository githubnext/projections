---
section: fixes
---

- **`nuget-dependencies` in a nested projection handles projects outside its directory** (#2064), with or without a script. A project named in `inputs.projects` with `..` (`../Shared/Shared.csproj`) is restored, where before the restore failed. A project reference to one is related to its project by its path in the repository, even when another project has the same name. An assets file in `inputs.assetsPaths` outside the directory that Git ignores is named as ignored rather than as missing. A definition that imports assets files runs no `dotnet`, so the runner reads its files as it does any built-in's that reads files alone, and `projections doctor` no longer warns that it borrows installed dependencies. A reference between imported projects is related by the paths their assets record when the project files aren't in scope, as when the import is scoped to its assets files.
