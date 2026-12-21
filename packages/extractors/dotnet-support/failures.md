# When extraction fails

When the helper fails, the error leads with its summary: the type and message of
each exception in the failure's chain and, for an assembly that couldn't be
loaded, the assembly and version requested and the copies the runtime, the
application and its shared frameworks offer. As much of the stack trace as fits
follows, and the count of lines left out, including what the application wrote
before it failed, with where all of it is
(`[34 more lines of output omitted; the whole error is in the run's log]`). All
the helper wrote then goes to stderr, the run's log, too: outside CI, the file
the CLI's failure names. The helper writes the summary last, after the stack
trace, so it survives however long the trace is: only the end of a long stderr
is kept.

What a failure says where others read it (a pull request comment, a job summary)
is the extractor's own words
([decision 0034](../../../.decisions/0034-failure-summaries-are-the-sdks-words.md)):
a failed helper by its exception's type
(`The .NET helper failed with System.InvalidOperationException`), the
exception's message being the first error, which only the run's log shows; a
`dotnet` that can't be run, or that lacks the SDK the repository's `global.json`
selects, as that requirement and what to do about it; an input that isn't valid
as the input and what to set it to.

A failed `dotnet build`, `restore` or `publish` is reported by its errors first:
its distinct error lines (`error CS0103: …`, `error NETSDK1147: …`,
`error NU1301: …`, MSBuild's `error : …`), then how many errors, warnings and
other lines were left out, then its last lines, within the 3 KiB a failure
shows. A large project's analyzers can write thousands of warnings after its
first error, which the end of its output alone would show instead.

## A build that fails

When the project's build fails, the extractor reports it as the extractor
protocol's
[failure report](../../../docs/contracts/extractors.md#failures-and-warnings):
which project failed to build, how many errors MSBuild reported, and the first,
at its file and line relative to the project instead of the workspace's absolute
path. When that error is a name the sources use that doesn't exist (`CS0103`,
`CS0246`, `CS0234`, or Visual Basic's and F#'s), the report adds that the
repository may generate it before it builds: resource classes or a type catalog
that a build script writes. A workspace runs that script only as a
[prepare step](../../../docs/runner/environments.md). What MSBuild said, errors
first, stays on stderr and in the run's log.

A build that fails without an error line MSBuild locates is reported at the
project, as a build that failed, with what `dotnet` said as its first error.

## A Windows-only project

For `dotnet-public-api`, a Windows-only project (a `-windows` target framework,
`UseWPF` or `UseWindowsForms`) that the SDK refuses to build off Windows
(`NETSDK1100`) is built again with `-p:EnableWindowsTargeting=true`, so its
public API is read on Linux and macOS too. Only that project gets the property,
since it makes a restore download the Windows targeting packs, which an offline
cache or private feed may lack. If that build fails too (the project overrides
the property, or its feeds lack the targeting packs), the extraction is empty
with a limitation naming the project and the first error. `dotnet-di` and
`efcore-schema` keep the SDK's error: they read an application by loading it,
and the Windows desktop runtime it needs doesn't run off Windows.
