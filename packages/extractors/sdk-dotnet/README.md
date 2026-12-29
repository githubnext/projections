---
description: The .NET extractor SDK (net10.0, the base class library alone), its tests and, as they land, its libraries
---

# The .NET extractor SDK

`GitHubNext.Projections.Extractor`, the extractor SDK for .NET, is being built
in phases
([the plan](../../../docs/design/proposals/extractor-sdks.md#phase-1-the-net-sdk-and-its-libraries)).
It targets `net10.0` and depends on the base class library alone, and it passes
every tier of the
[conformance suite](../../../docs/contracts/extractors.md#conformance)
(`.sdks/dotnet.yaml`; the cases its types rule out are declared in
[`gaps.json`](../../schemas/fixtures/sdk/gaps.json)). Its packages are on
NuGet.org ([installing](#installing)).

```csharp
using GitHubNext.Projections.Extractor;

return Extractor.Run(request =>
{
    var entities = request.Files()
        .Where(path => path.EndsWith(".csproj", StringComparison.Ordinal))
        .Select(path => new Entity { Id = $"project:{path}", Kind = "project", Label = path })
        .ToList();
    return new Extraction { ProtocolVersion = 0, Schema = "graph/v0", Entities = entities, Relationships = [] };
});
```

An exception the extractor doesn't catch is reported in the SDK's words alone: a
pull request or CI artifact shows which stage failed, how a tool `Request.Run`
ran ended, or the exception's type
(`The extractor failed with System.InvalidOperationException`), and where the
whole error is, never its message, which can hold a tool's output or a secret.
**To share why, throw `Extractor.Fail` with a reason in your own words**,
keeping tool output and secrets out of it:
`throw Extractor.Fail("No App.csproj in the project: set inputs.project");`.
`Extractor.Run(extract, summaries: Summaries.Messages)` designates your
exceptions' messages for output instead: you are then responsible for none of
them holding a tool's output or a secret, and a tool's error still says only the
SDK's words. Either way, a tool run with a `ToolCommand.Purpose`, what the
extractor was doing in your words, leads the summary with it
(`Building the application failed: dotnet exited with exit code 1`); you are
responsible for it holding no tool output and no secret.

On Windows, a tool resolved to a `.cmd` or `.bat` file (including a bare name
found through `PATHEXT`) refuses arguments containing `" % & | < > ^ !` or a
line break. The error identifies the argument's position, not its contents:
those characters cannot be passed literally to a batch file. Use a program
rather than a batch file, or explicitly run `cmd.exe` with an authored command
line.

`Request.Write` writes a number past JavaScript's safe-integer range in an
item's `data` or the `metadata` as an
[exact number](../../../docs/contracts/extractions.md#exact-numbers), telling an
integer from a double by its type: a `long`, `ulong`, `Int128` or `BigInteger`
is an integer and a `double` or `float` a double. A number in a `JsonNode` that
holds only JSON text (one `JsonNode.Parse` or `JsonSerializer.SerializeToNode`
made) has lost its type, so it is read by its text: digits alone are an integer.
The domain factories serialize their records so that a double stays one, but
`JsonSerializer.SerializeToNode` with its default options writes a `double` from
2^53 to 1e17 without an exponent (`1e16` as `10000000000000000`), which is then
written as the integer `{"exactNumber": "10000000000000000"}` rather than the
double `"1e+16"`. To keep such a double one, put it in the data as a value
(`new JsonObject { ["max"] = 1e16 }`, or `JsonValue.Create(1e16)`).

- `GitHubNext.Projections.Extractor`: the entry point (`Extractor.Run`,
  `Extractor.Fail`, which [publish](../../../docs/contracts/extractor-result.md)
  the extraction or failure report to the file the request names, so stdout is
  free for any output, and `Extractor.Log`, which writes diagnostics to stderr);
  the request, its accessors, the revision's files and the subject's anchors;
  warnings and failures; paths read inside the revision and tools run with
  bounded output (`Request.ReadText`, `Request.Run`); canonical JSON, generated
  values and token estimates; pipelines of stages (`Pipeline<TContext>`,
  `Stage<TContext>`, `Graph`).
- `GitHubNext.Projections.Extractor.Testing`: the extension conformance harness
  (`Preservation.Compose`).
- `GitHubNext.Projections.Extractors.DotnetServices`, `.EfCore` and
  `.PublicApi`: the libraries of the .NET built-ins (`dotnet-di`,
  `efcore-schema` and `dotnet-public-api`). Each holds the
  [fact kinds](../../../docs/contracts/facts.md#kinds) the .NET helper gathers
  for it, typed (`EfCoreFacts.Kinds`), the built-in's named stages and
  `Defaults` (the READMEs of
  [`.DotnetServices`](GitHubNext.Projections.Extractors.DotnetServices/README.md),
  [`.EfCore`](GitHubNext.Projections.Extractors.EfCore/README.md) and
  [`.PublicApi`](GitHubNext.Projections.Extractors.PublicApi/README.md)).
- [`GitHubNext.Projections.Extractors.Aspire`](GitHubNext.Projections.Extractors.Aspire/README.md):
  the library of `aspire-app-model`, which reads an Aspire AppHost's C# and
  project files itself, with no helper or SDK, its named stages and `Defaults`.
- [`GitHubNext.Projections.Extractors.Dotnet/`](GitHubNext.Projections.Extractors.Dotnet/README.md):
  the orchestration the .NET built-ins' libraries will share around the prebuilt
  helper (the project's build, the helper in its own process and failure
  reporting), ported from `dotnet-support`. It is internal source, compiled into
  each library that uses it, and into its tests.

`GitHubNext.Projections.Extractors.Dotnet/Facts/` isn't a package: it is the
.NET extractors' private [facts](../../../docs/contracts/facts.md) format, the
helper's JSON, read by `internal` source each of them compiles in.

`tools/sdkgen` generates `GitHubNext.Projections.Extractor/Contract/` (the
contract's constants, shared messages and token weights) and
`GitHubNext.Projections.Extractor/Schema/` (the protocol's and domain schemas'
types) from the SDK contract
([`contract.json`](../../schemas/fixtures/sdk/contract.json)) and the published
schemas, and the facts types from their schemas in `Facts/schemas`; don't edit
them, `tools fix --only sdkgen` regenerates them. Everything else is written by
hand. `conformance/` is the suite's driver, and `test/` the SDK's own tests.

## Installing

Reference a package from NuGet.org at the version of the CLI that runs your
extractor:

```sh
dotnet add package GitHubNext.Projections.Extractors.EfCore --version 0.15.0
```

`GitHubNext.Projections.Extractors.DotnetServices`, `.EfCore` and `.PublicApi`
carry the prebuilt .NET helper, which your build and `dotnet publish` copy
beside your program as `projections-dotnet-helper/`, once however many of them
you reference; each depends on `GitHubNext.Projections.Extractor` at the same
version, so you reference only the libraries you use.

Each release also attaches every package as
`GitHubNext.Projections.<name>.<version>.nupkg`, with a `.sha256` and the
attestation the release's approval made, for a team that keeps its own copies.
This checks one, holding the certificate to the approval workflow at that
version's tag exactly, since `gh`'s `--signer-workflow` matches a prefix (up to
gh 2.101.0):

```sh
version=0.15.0 # for example
signer="https://github.com/githubnext/projections/.github/workflows/release-approval.yml@refs/tags/v$version"
gh attestation verify "GitHubNext.Projections.Extractors.EfCore.$version.nupkg" --repo githubnext/projections \
  --signer-workflow githubnext/projections/.github/workflows/release-approval.yml --source-ref "refs/tags/v$version" \
  --format json | jq -e --arg signer "$signer" --arg ref "refs/tags/v$version" \
  'length > 0 and all(.[]; .verificationResult.signature.certificate
    | .subjectAlternativeName == $signer and .sourceRepositoryRef == $ref)'
```

Maintainers: [NuGet publishing](../../../docs/maintainers/nuget-publishing.md)
says how the packages are packed, checked and published.

## From a built-in name

The .NET extractors are their packages: each is its package's `Run()`, which a
program of your own runs as a custom extractor. Their built-in names still run,
with a warning, through the copy the CLI bundles, for one minor release, and
then go
([0102](../../../.decisions/0102-built-ins-bundled-until-their-package-publishes.md)):

| Built-in name       | Package                                            | `Program.cs` returns    |
| ------------------- | -------------------------------------------------- | ----------------------- |
| `dotnet-di`         | `GitHubNext.Projections.Extractors.DotnetServices` | `DotnetDi.Run()`        |
| `efcore-schema`     | `GitHubNext.Projections.Extractors.EfCore`         | `EfCoreSchema.Run()`    |
| `dotnet-public-api` | `GitHubNext.Projections.Extractors.PublicApi`      | `DotnetPublicApi.Run()` |
| `aspire-app-model`  | `GitHubNext.Projections.Extractors.Aspire`         | `AspireAppModel.Run()`  |

To move a definition that names `efcore-schema`, say:

1. **Write the program**, `tools/Projections/Projections.csproj`, referencing
   the package at the version of the CLI that runs it (0.15.0 here):

   ```xml
   <Project Sdk="Microsoft.NET.Sdk">
     <PropertyGroup>
       <OutputType>Exe</OutputType>
       <TargetFramework>net10.0</TargetFramework>
     </PropertyGroup>
     <ItemGroup>
       <PackageReference Include="GitHubNext.Projections.Extractors.EfCore" Version="0.15.0" />
     </ItemGroup>
   </Project>
   ```

   and its `Program.cs`, the built-in as it was, or with stages of your own
   ([Extending](GitHubNext.Projections.Extractors.EfCore/README.md#extending)):

   ```csharp
   using GitHubNext.Projections.Extractors.EfCore;

   return EfCoreSchema.Run();
   ```

2. **Run it from the definition** in place of the name, from its source with
   `dotnet run`. The program comes from the definition's revision, in a copy
   that holds only committed files, so a `bin/` built beforehand isn't there.
   Keep the definition's `inputs`, and name what the built-in gave it by
   default: its renderer (`database`, `dependency-injection`, `api` or
   `architecture`), the five-minute timeout of the three that build your
   application (a custom extractor's default is 30 seconds, as
   `aspire-app-model`'s was), and for `dotnet-public-api` its
   `"comparator": "api-compatibility"`:

   ```json
   {
     "id": "database",
     "extractor": {
       "command": ["dotnet", "run", "--project", "tools/Projections", "-c", "Release"],
       "sources": ["tools/Projections"]
     },
     "renderer": "database",
     "inputs": {"project": "src/App/App.csproj"},
     "execution": {
       "environment": ["HOME", "USERPROFILE", "DOTNET_ROOT", "NUGET_PACKAGES"],
       "network": true,
       "timeoutMs": 300000
     }
   }
   ```

   The SDK writes the extraction to the file the request names, so what
   `dotnet run` prints while it builds never reaches it. `dotnet` picks its SDK
   by the `global.json` in or above the definition's project, and the program
   targets .NET 10, so that SDK must be 10 or later: a `global.json` that pins
   an older one needs to let it roll forward (`"rollForward": "latestMajor"`),
   which your application's build then uses too. The built-in name needed only
   the .NET 10 runtime beside your SDK. It builds and starts your application,
   as the built-in did, so it runs only with `--trust` and reaches the NuGet
   feeds and whatever the application's startup names (`"network": true`).

## Building and testing

`global.json` pins the .NET SDK this directory builds with; packages restore
through the repository's `nuget.config`.

```sh
tools test packages/extractors/sdk-dotnet       # dotnet test of GitHubNext.Projections.slnx
tools check --only dotnet                       # dotnet format --verify-no-changes, and a build with warnings as errors
tools test sdk-conformance                      # every SDK's conformance driver, this one's included
tools fix --only dotnet-format                  # dotnet format
```

Every project builds with warnings as errors and enforces the code style in
`.editorconfig`, so a build fails on what `dotnet format` would change. Restores
are locked: after changing a package version in `Directory.Packages.props`, run
`dotnet restore --force-evaluate` to update each `packages.lock.json`.

`cmd/<built-in>` is each .NET built-in's program, its library's `Defaults` as an
extractor process. `node packages/extractors/dotnet-support/scripts/publish.mjs`
publishes them, framework-dependent on .NET 10, into `cmd/publish/` beside the
prebuilt helper, and the CLI embeds them (`helpers/dotnet-programs`),
first-party assemblies only. Without this SDK at build time the CLI is built
without them, and the built-ins they draw say so.
