---
section: fixes
---

- **A failed .NET build or restore names its errors, not the warnings after them** (#PR). A failure kept only the end of `dotnet`'s output, and a large project's analyzers can write thousands of warnings after its first error, so a failed `dotnet-di`, `dotnet-public-api` or `efcore-schema` build showed "[earlier output omitted]" and a run of `CA1822` warnings, and the sweep summary named a warning. A failed `dotnet build`, `restore` or `publish` now reports its distinct error lines (`error CS0103`, `error NETSDK…`, `error NU…`, MSBuild's `error :`) first, then how many errors, warnings and other lines it left out, then its last lines.
- **`nuget-dependencies` skips projects whose package feed can't be reached or refuses access** (#PR). One project restoring from a private feed (`NU1301` or `NU1801`, or a 401, 403 or 407 response), such as a docs sample, failed the extraction on every revision. It is now left out with a limitation naming it and the error, without any credentials in the feed's URL, as projects needing a missing workload are; the extraction fails only when every project is skipped.
