# OpenRewrite data tables

This extractor reads the data tables a project's own
[OpenRewrite](https://docs.openrewrite.org/) or Moderne run exported, and maps
them to a graph:

- which external packages (or types) each Java source file uses, grouped in its
  build module;
- which artifacts each build project resolves.

Compared across a pull request, such as a framework migration a recipe
generated, it shows the migration as structure instead of text: which packages
each file stopped and started using, and which artifacts went away or arrived.

It runs nothing. It reads CSV files from the revision with Projections' own
parser, and pulls in no third-party code: no JVM, no build, no download, and no
call to Moderne. Producing the tables is up to the project: its own OpenRewrite
plugin run, or its own Moderne export.

<!-- generated: facts -->

- ID: `openrewrite-data-tables`
- Extraction schema: [`graph/v0`](../../reference/schemas/graph.md)
- Drawn by default with: [`architecture`](../renderers/graph.md)
- Needs `--trust`: No (`none`)
- Suggested when the repository has:
  `**/org.openrewrite.java.table.TypeUses.csv`,
  `**/org.openrewrite.java.table.MethodCalls.csv`,
  `**/org.openrewrite.maven.table.DependenciesInUse.csv`

<!-- end generated: facts -->

## When to use it

Use it to review changes to Java code whose meaning depends on types: framework
and library migrations (JUnit 4 to 5, `javax` to `jakarta`, one logging API to
another), API deprecations, and dependency upgrades.

OpenRewrite builds its tables from type-attributed source. A call through a
static import, such as `assertTrue(…)`, is attributed to the type that declares
it, so the projection can tell `org.junit.Assert` from
`org.junit.jupiter.api.Assertions` even though the line reads the same before
and after.

## Produce the tables

The tables come from three of OpenRewrite's search recipes, run with data-table
export turned on:

<!-- prettier-ignore -->
| Recipe | Data table it writes |
|---|---|
| `org.openrewrite.java.search.FindTypes` | `org.openrewrite.java.table.TypeUses` |
| `org.openrewrite.java.search.FindMethods` | `org.openrewrite.java.table.MethodCalls` |
| `org.openrewrite.maven.search.DependencyInsight` or `org.openrewrite.gradle.search.DependencyInsight` | `org.openrewrite.maven.table.DependenciesInUse` |

List the packages you want to see in a declarative recipe, for example
`rewrite.yml` at the project's root:

```yaml
---
type: specs.openrewrite.org/v1beta/recipe
name: com.example.ApiUsage
displayName: API usage for Projections
recipeList:
  - org.openrewrite.java.search.FindTypes:
      fullyQualifiedTypeName: org.junit..*
  - org.openrewrite.java.search.FindMethods:
      methodPattern: org.junit..* *(..)
  - org.openrewrite.maven.search.DependencyInsight:
      groupIdPattern: "*junit*"
      artifactIdPattern: "*"
```

Then run the recipe with export turned on. Use whichever plugin version your
build already uses:

- **Maven:**

  ```sh
  mvn org.openrewrite.maven:rewrite-maven-plugin:<version>:dryRun \
    -Drewrite.activeRecipes=com.example.ApiUsage -Drewrite.exportDatatables=true
  ```

  The plugin writes the tables to `target/rewrite/datatables/<timestamp>/`.

- **Gradle:** set `exportDatatables = true` in the `rewrite { }` block and run
  `rewriteDryRun`. The plugin writes the tables to
  `<build directory>/reports/rewrite/datatables/<timestamp>/`.
- **Moderne:** export each data table as CSV, and name each file after its
  table, as in the table below.

Copy the CSV files into a directory that Git doesn't ignore, such as
`.github/projections/openrewrite/`. Then commit them with the change they
describe, or have CI write them before Projections runs. Projections reads only
the revision's files, and a `target/` or `build/` directory is usually ignored.

## What it reads

Each CSV file in the `tables` directories is one table. A file is identified by
the `# @name …` line the plugins write above its header, or else by its file
name: the table's class, such as `org.openrewrite.java.table.TypeUses.csv`, or
its simple name, such as `TypeUses.csv`. Files for other tables are ignored, and
listed in the extraction's `metadata.ignoredFiles`.

Columns are matched by OpenRewrite's own names: the table row's field name,
which the plugins write as the header, or its display name. Other columns are
ignored.

<!-- prettier-ignore -->
| Table | Columns read (field name / display name) |
|---|---|
| `TypeUses` | `sourceFile` / `Source file`, `concreteType` / `Concrete type` |
| `MethodCalls` | `sourceFile` / `Source file`, `className` / `Class name`, `methodName` / `Method name` |
| `DependenciesInUse` | `projectName` / `Project name`, `sourceSet` / `Source set`, `groupId` / `Group`, `artifactId` / `Artifact`, `version` / `Version`, `scope` / `Scope` |

Any subset of the three tables is enough; `metadata.missingTables` names the
ones it didn't find. A table missing a column fails the extraction with an error
that names the file, the missing column and the columns the file has.

The graph it builds:

<!-- prettier-ignore -->
| Item | Kind | Notes |
|---|---|---|
| A build module | `module` | The directory before a source file's `src/`, or `.`. It contains the module's sources and its build project. |
| A source file | `source` or `test-source` | `test-source` under `src/test/` (and `src/testFixtures/`, `src/integrationTest/`, `src/it/`). |
| A package | `package` | Every package a source uses. |
| A type | `type` | Only with `detail: "type"`; each package contains its types. |
| A build project | `project` | As `DependenciesInUse` names it. |
| An artifact | `artifact` | `groupId:artifactId`, with its `version` (or `versions`, when projects disagree). |
| `uses` | relationship | A source to a package: `data.types` lists the types it uses, and `data.members` the methods it calls (`Assertions.assertTrue`). With `detail: "type"`, a source to a type, with the methods. |
| `depends-on` | relationship | A project to an artifact: `data.version` and `data.scope`. |

A type with no package (an unresolved type) is left out, and listed in
`metadata.unattributedTypes`.

## Options

<!-- generated: inputs -->
<!-- prettier-ignore -->
| Input | Meaning |
|---|---|
| `detail` | package (default: each source file's uses of each package) or type (of each type, drawn inside its package). |
| `packages` | Array of package prefixes to show; default every package the tables name. |
| `projects` | Build project names (DependenciesInUse's projectName) to their module directories, for names that aren't a module's directory name. |
| `tables` | Directory (or array of directories and .csv files) holding the exported data tables; default the one directory with files named after them. |

<!-- end generated: inputs -->

- **`tables`:** a directory's own CSV files are read, not those in its
  subdirectories. Without `tables`, the extractor looks for the one directory
  holding files named after the tables; it's an error when several do.
- **`detail`:** with `type`, each package is drawn as a boundary around the
  types used from it.
- **`packages`:** `["org.junit"]` keeps `org.junit` and `org.junit.jupiter.api`,
  but not `org.junitpioneer`.
- **`projects`:** maps names to directories, for example
  `{"Larkspur Core": "larkspur-core"}`. Without a mapping, a project is placed
  in the module whose directory has its name, or in the only module. Any project
  left over is drawn outside the modules and listed in
  `metadata.unplacedProjects`.

When `tables` names paths that a revision doesn't have (the revision predates
them), the extraction is empty and lists them as missing inputs.

## What a comparison shows

The extractor's test fixture and the graph renderer's
`openrewrite-junit5-migration` scenario hold a synthetic example: the tables of
an invented project, Larkspur, whose tests move from JUnit 4 to JUnit 5, as
OpenRewrite's JUnit 5 migration recipes do.

- **Before:** the tests use `org.junit` (`Assert`, `Before`, `Rule`, `Test`),
  `org.junit.rules` (`TemporaryFolder` and its `Builder`) and
  `org.junit.runners` (`Parameterized`). The build project depends on
  `junit:junit` 4.13.2.
- **After:** those `uses` are removed. New ones go to `org.junit.jupiter.api`,
  including the statically imported `Assertions` calls,
  `org.junit.jupiter.api.io` (`TempDir`) and `org.junit.jupiter.params`.
  `junit:junit` is removed, the JUnit Jupiter and Platform artifacts are added,
  and `mockito-core`'s version changes. The Mockito and Hamcrest uses don't
  change.

That nothing uses `org.junit` any more is visible at a glance; in the text diff,
you have to search for it.

## Start from this definition

<!-- generated: definition -->

```json
{
  "extractor": "openrewrite-data-tables",
  "id": "openrewrite-data-tables",
  "renderer": "architecture",
  "title": "OpenRewrite data tables"
}
```

<!-- end generated: definition -->

To name the tables' directory and show only some packages:

```json
{
  "id": "test-api-usage",
  "title": "Test API usage",
  "extractor": "openrewrite-data-tables",
  "inputs": {"tables": ".github/projections/openrewrite", "packages": ["org.junit", "org.mockito"]},
  "renderer": "architecture"
}
```

## Limitations

- **The tables must match the revision.** Projections doesn't run OpenRewrite,
  so tables left over from an earlier run describe that run's code. Regenerate
  them with the change, or produce them in CI.
- **It shows only what the recipes searched for.** The recipe's type patterns
  decide what the tables hold. Search the packages the change is about, not
  `*..*`.
- **Type attribution is OpenRewrite's.** A run without the project's compiled
  classes on the classpath attributes fewer calls; the plugins' `dryRun` and
  `run` goals compile first.
- **One repository.** The tables of a multi-repository Moderne export must be
  filtered to one repository's rows first.

## Related

- [`architecture` presentation](../renderers/graph.md#architecture): draws
  modules, and packages in `type` detail, as boundaries.
- [`spring-di`](spring-di.md): another JVM projection, which runs the
  application instead.
