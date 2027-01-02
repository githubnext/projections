# Built-in modules for Starlark scripts

> **Experimental.** Starlark scripts are an experiment
> ([decision 0210](../../.decisions/0210-conventions-are-code.md)). What a
> module offers may change in any release; the changelog says when it does.

[Customize a built-in with a Starlark script](starlark-scripts.md) says what a
script is, what it has and what it can't do, with the modules of the built-ins
that read OpenAPI, Kubernetes, SQL, GraphQL, Terraform modules and GitHub
Actions. These built-ins offer modules too, each composed the same way: a script
starts from the module's `defaults(options)` and puts its own stages before or
after the built-in's.

## Dependency lockfiles

The lockfile readers offer the same, each as its own module, with the stage
names and a factory for each stage that takes its inputs as named arguments,
checked as the definition's are:

| Built-in                     | Module                   | Stages                                     | Factories                                                                                                                               |
| ---------------------------- | ------------------------ | ------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------- |
| `bundler-dependencies`       | `@projections/bundler`   | `FILES`, `READ`, `GRAPH`                   | `files(gemspec = None, lockfile = None)`, `read()`, `graph()`                                                                           |
| `composer-dependencies`      | `@projections/composer`  | `PROJECTS`, `LOCKFILES`, `GRAPH`           | `projects(root = None, exclude = [])`, `lockfiles()`, `graph()`                                                                         |
| `mix-dependencies`           | `@projections/mix`       | `PROJECTS`, `LOCKFILE`, `GRAPH`            | `projects(root = None)`, `lockfile()`, `graph()`                                                                                        |
| `cargo-dependencies`         | `@projections/cargo`     | `METADATA`, `PACKAGES`, `GRAPH`            | `metadata(path = None, manifest = None, cargo = None)`, `packages()`, `graph()`                                                         |
| `go-dependencies`            | `@projections/go`        | `MANIFEST`, `REQUIREMENTS`, `GRAPH`        | `manifest(module = None)`, `requirements()`, `graph()`                                                                                  |
| `python-dependencies`        | `@projections/python`    | `PROJECTS`, `LOCKFILE`, `GRAPH`            | `projects(root = None, manager = None, requirements = None)`, `lockfile()`, `graph()`                                                   |
| `nuget-dependencies`         | `@projections/nuget`     | `ASSETS`, `GRAPH`, `LIMITATIONS`           | `assets(paths = None, projects = None, dotnet = None)`, `graph()`, `limitations()`                                                      |
| `swift-package-dependencies` | `@projections/swift`     | `PACKAGES`, `PINS`, `GRAPH`, `LIMITATIONS` | `packages(root = None, manifest = None, manifest_json_path = None, swift_path = None)`, `pins(root = None)`, `graph()`, `limitations()` |
| `workspace-dependencies`     | `@projections/workspace` | `WORKSPACE`, `LOCKFILE`, `GRAPH`           | `workspace(root = None, package_manager = None)`, `lockfile()`, `graph()`                                                               |

A team's stage goes after the graph stage, and its context is the graph context
those built-ins share. Before the graph stage, the context fails.

| Method                               | What it does                                                                                                                                                                                                                                            |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `entities(kind = None, type = None)` | The project and its packages, each a `graph/v0` entity (`id`, `kind`, `label`, `data`, `evidence`). `kind` is `project` or `package` for most; each built-in's README names its kinds (`external-package`, `target`, `product`, `target-framework`, …). |
| `entity(id)`                         | One entity, or `None`.                                                                                                                                                                                                                                  |
| `relationships(kind = None)`         | The relationships drawn: what depends on what.                                                                                                                                                                                                          |
| `remove(id)`                         | Removes an entity, what it contains, and every relationship to them.                                                                                                                                                                                    |
| `value(id, name, value)`             | Sets one of an entity's values (`data[name]`): a string, number, bool or `None`. A value the graph stage drew from the lockfile, such as a package's `version`, isn't a script's to change; its own are.                                                |
| `add(entity, evidence_from = [])`    | Adds an entity: a dict with at least `id`, `kind` and `label`.                                                                                                                                                                                          |
| `relate(kind, source, target)`       | Relates two entities with a relationship of `kind`.                                                                                                                                                                                                     |
| `warn(message, at = None)`           | Reports a warning, at the file the entity `at` names is drawn from, else (or when its evidence names none) at the script's line.                                                                                                                        |

A team's convention, which names the owner of its own packages:

```python
load("@projections/bundler", "bundler")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return bundler.defaults(options).after(bundler.GRAPH, stage("acme/owners", owners))

def owners(context):
    for package in context.entities(kind = "package"):
        if package["label"].startswith("acme"):
            context.value(package["id"], "owner", "platform")
```

A factory reads only its own stage's inputs. So a script that moves
`swift-package-dependencies` to another root replaces both stages that read it,
`swift.packages(root = ...)` and `swift.pins(root = ...)`; otherwise the pins
still come from the definition's root. Only a static read or an import
(`manifest = "static"`, or `manifest_json_path`) can move in the script: a stage
that runs `swift package dump-package` runs only as the definition's inputs say,
so to run Swift in another root, set `inputs.root` in the definition instead.

Each built-in's `tests/script.rs` checks that a script's convention gives
exactly the extraction the same stage in Rust does.

## Terraform plans

`terraform-infrastructure` offers the same, as `@projections/plan`:
`"extractor": {"builtin": "terraform-infrastructure", "script": "<path>.star"}`.
Its `options` are `planJsonPath`, or `terraformPath` with `planPath`, or
`terraformPath` with `directory` and `planArguments`, as the built-in read them.

- **`load("@projections/plan", "plan")`** gives `plan.defaults(options)`; the
  stage names `plan.PLAN` and `plan.GRAPH`; a factory for each
  (`plan.plan(path = None, saved = None, terraform = None, directory = None, arguments = None)`,
  `plan.graph()`); and `plan.VERSION`.
- **The context** is the graph context the lockfile readers share (above), over
  the resources, data sources and modules the plan changes, after `plan.GRAPH`.
  A value Terraform marks sensitive already reads `(sensitive value)`, so a
  script can't copy it; what the plan says stays as it says it.

```python
load("@projections/plan", "plan")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return plan.defaults(options).after(plan.GRAPH, stage("acme/owners", owners))

def owners(context):
    for resource in context.entities(kind = "resource"):
        if resource["data"]["type"].startswith("aws_db_"):
            context.value(resource["id"], "owner", "data-platform")
```

## Azure what-if results

`azure-what-if` offers the same, as `@projections/azure`:
`"extractor": {"builtin": "azure-what-if", "script": "<path>.star"}`. Its
`options` are `whatIfJsonPath` with `templateJsonPath`, or the Azure CLI's
(`azPath`, `templateFile`, `scope`, `resourceGroup`, `mode`, `location`,
`managementGroupId`, `subscription` and `parameters`), as the built-in read
them.

- **`load("@projections/azure", "azure")`** gives `azure.defaults(options)`; the
  stage names `azure.WHAT_IF`, `azure.RESOURCES`, `azure.CONTAINMENT`,
  `azure.REFERENCES` and `azure.DEPENDENCIES`; a factory for each
  (`azure.what_if(path = None, template = None, az = None, template_file = None, scope = None, resource_group = None, mode = None, location = None, management_group_id = None, subscription = None, parameters = None)`,
  `azure.resources(secret_words = [], identifiers = [], back_references = [])`,
  `azure.containment()`, `azure.references(back_references = [])`,
  `azure.dependencies()`); and `azure.VERSION`.
- **Secrets are data.** `azure.resources` takes the words that, anywhere in a
  property's name, say it holds a secret (`secret_words`, besides the
  built-in's), and the name endings that say a property only identifies one
  (`identifiers`, such as `id`). Both are case-insensitive, and nothing of the
  script runs while the payloads are read.
- **The context** is the graph context the lockfile readers share (above), over
  the resources and resource groups, after `azure.CONTAINMENT`. A property that
  holds a secret already reads `(sensitive value)`, so a script can't copy it;
  what the what-if result says stays as it says it. `relationships()` includes
  the references drawn so far. A resource a script removes is left out of the
  later stages too, so the references and dependencies after it draw nothing to
  it.

```python
load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    peppers = azure.resources(secret_words = ["pepper"])
    return azure.defaults(options).replace(azure.RESOURCES, peppers).after(azure.DEPENDENCIES, stage("acme/owners", owners))

def owners(context):
    for vault in context.entities(type = "Microsoft.KeyVault/vaults"):
        context.value(vault["id"], "owner", "security")
```

## Tetragon policies

`tetragon-policies` offers the same, as `@projections/tetragon`:
`"extractor": {"builtin": "tetragon-policies", "script": "<path>.star"}`. Its
`options` are its inputs as the built-in read them (`renderedManifestsPath`, or
`helm`, `kustomize`, `paths` and `exclude`; `namespace`, `crdPath`,
`agentValuesPath`, `kernelProfilesPath` and `workloadPaths`).

- **`load("@projections/tetragon", "tetragon")`** gives
  `tetragon.defaults(options)`; the stage names `tetragon.SOURCES`,
  `tetragon.CRDS`, `tetragon.POLICIES`, `tetragon.AGENT`, `tetragon.KERNELS` and
  `tetragon.WORKLOADS`; a factory for each
  (`tetragon.sources(rendered = None, helm = None, kustomize = None, paths = None, exclude = None)`,
  `tetragon.crds(paths = None)`, `tetragon.policies(namespace = None)`,
  `tetragon.agent(path = None)`, `tetragon.kernels(path = None)`,
  `tetragon.workloads(paths = None, namespace = None)`); and `tetragon.VERSION`.
  `helm` and `kustomize` are dicts as `inputs.helm` and `inputs.kustomize`, and
  run only as the definition's own inputs say.
- **The context** is the graph context the lockfile readers share (above), over
  the policies, probes, selectors, hooks and subjects, after
  `tetragon.POLICIES`, and what the deployment stages after it add (the agent,
  kernels and workloads, and their findings). What the policies say stays as
  they say it. A policy a script removes takes its probes and selectors with it,
  and the later stages leave it out, so the workloads stage relates no workload
  to it.

```python
load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after(tetragon.WORKLOADS, stage("acme/owners", owners))

def owners(context):
    for policy in context.entities(kind = "policy"):
        if policy["data"]["enforcing"]:
            context.value(policy["id"], "owner", "security")
```

## GitHub agentic workflows

`github-agentic-workflows` offers the same, as `@projections/agentic`:
`"extractor": {"builtin": "github-agentic-workflows", "script": "<path>.star"}`.
Its `options` are `paths`, `exclude`, `classes` and `groups`, as the definition
writes them.

- **`load("@projections/agentic", "agentic")`** gives
  `agentic.defaults(options)`; the stage names `agentic.FILES`,
  `agentic.WORKFLOWS`, `agentic.LOCKS`, `agentic.CAPABILITIES`, `agentic.GROUPS`
  and `agentic.GRAPH`; a factory for each
  (`agentic.files(paths = None, exclude = None)`,
  `agentic.workflows(classes = None)`, `agentic.locks()`,
  `agentic.capabilities(classes = None)`, `agentic.groups(groups = None)`,
  `agentic.graph()`), where `classes` is a dict of class name to globs and
  `groups` is `"prefix"` or a dict of group name to globs, as the inputs are;
  and `agentic.VERSION`.
- **The context** is the graph context the lockfile readers share (above), over
  the workflows and their groups, after `agentic.GRAPH`. What the workflows say
  stays as they say it.

```python
load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return agentic.defaults(options).after(agentic.GRAPH, stage("acme/owners", owners))

def owners(context):
    for workflow in context.entities(kind = "workflow"):
        if workflow["data"].get("group") == "docs-bot":
            context.value(workflow["id"], "owner", "docs")
```

## MCP servers

`mcp-server` offers the same, as `@projections/mcp`:
`"extractor": {"builtin": "mcp-server", "script": "<path>.star"}`. Its `options`
are `command` and `directory`, or `configuration`, as the built-in read them.

- **`load("@projections/mcp", "mcp")`** gives `mcp.defaults(options)`; the stage
  names `mcp.LAUNCH`, `mcp.LIST` and `mcp.ENTITIES`; a factory for each
  (`mcp.launch(command = None, directory = None, file = None, server = None)`,
  `mcp.list()`, `mcp.entities()`); and `mcp.VERSION`. The server starts only as
  the definition's own inputs say, so `mcp.launch` takes only those.
- **The context** is the graph context the lockfile readers share (above), over
  the server's tools, prompts, resources and resource templates, after
  `mcp.ENTITIES`. What the server lists (a tool's description, its schema and
  contract) stays as it lists it; a script adds its own values and
  relationships.

```python
load("@projections/mcp", "mcp")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return mcp.defaults(options).after(mcp.ENTITIES, stage("acme/review", review))

def review(context):
    for tool in context.entities(kind = "tool"):
        if tool["id"].startswith("tool:delete_"):
            context.value(tool["id"], "review", "required")
```

## OpenRewrite data tables

`openrewrite-data-tables` offers the same, as `@projections/openrewrite`:
`"extractor": {"builtin": "openrewrite-data-tables", "script": "<path>.star"}`.
Its `options` are `tables`, `detail`, `packages`, `projects` and `root`, as the
built-in read them.

- **`load("@projections/openrewrite", "openrewrite")`** gives
  `openrewrite.defaults(options)`; the stage names `openrewrite.TABLES`,
  `openrewrite.USES` and `openrewrite.DEPENDENCIES`; a factory for each
  (`openrewrite.tables(paths = None, root = None)`,
  `openrewrite.uses(detail = None, packages = None, root = None)`,
  `openrewrite.dependencies(projects = None)`, where `projects` is a dict of
  build project name to module directory); and `openrewrite.VERSION`.
- **The context** is the graph context the lockfile readers share (above), over
  the modules, sources, packages, types and artifacts, after `openrewrite.USES`.
  What the tables say (an artifact's version, a use's members) stays as they say
  it. The dependencies stage only adds what isn't drawn yet, so a module a
  script removes before it may be drawn again; a script that leaves things out
  usually goes after `openrewrite.DEPENDENCIES`.

```python
load("@projections/openrewrite", "openrewrite")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return openrewrite.defaults(options).after(openrewrite.DEPENDENCIES, stage("acme/owners", owners))

def owners(context):
    for artifact in context.entities(kind = "artifact"):
        if artifact["id"].startswith("artifact:org.junit"):
            context.value(artifact["id"], "owner", "testing")
```

## Xcode projects

`xcode-modules` offers the same, as `@projections/xcode`:
`"extractor": {"builtin": "xcode-modules", "script": "<path>.star"}`. Its
`options` are `projects`, `configuration` and `imports`, as the built-in read
them.

- **`load("@projections/xcode", "xcode")`** gives `xcode.defaults(options)`; the
  stage names `xcode.PROJECTS`, `xcode.TARGETS`, `xcode.PINS`, `xcode.GRAPH` and
  `xcode.LIMITATIONS`; a factory for each (`xcode.projects(paths = None)`,
  `xcode.targets(configuration = None, imports = None)`, `xcode.pins()`,
  `xcode.graph(imports = None)`, `xcode.limitations(imports = None)`); and
  `xcode.VERSION`.
- **The context** is the graph context the lockfile readers share (above), over
  the targets and packages, after `xcode.GRAPH`. What the projects and pins say
  stays as they say it, a package's pin even where it has none, and a stage
  after the graph is skipped on a revision without a project.

```python
load("@projections/xcode", "xcode")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return xcode.defaults(options).after(xcode.GRAPH, stage("acme/owners", owners))

def owners(context):
    for target in context.entities(kind = "target"):
        if target["data"]["type"] == "application":
            context.value(target["id"], "owner", "apps")
```

## SCIP file references

`scip-file-references` offers the same, as `@projections/scip`:
`"extractor": {"builtin": "scip-file-references", "script": "<path>.star"}`. Its
`options` are `root`, and `index` or `indexer`, as the built-in read them.

- **`load("@projections/scip", "scip")`** gives `scip.defaults(options)`; the
  stage names `scip.INDEX`, `scip.DOCUMENTS`, `scip.DEFINITIONS`,
  `scip.REFERENCES` and `scip.GRAPH`; a factory for each
  (`scip.index(index = None, indexer = None, root = None)`,
  `scip.documents(root = None)`, `scip.definitions()`, `scip.references()`,
  `scip.graph()`); its guarantees, `scip.GUARANTEES.INDEX_READ`,
  `DOCUMENTS_READ`, `DEFINITIONS_FOUND`, `REFERENCES_FOUND` and `GRAPH_DRAWN`
  (checked: every connection is drawn), which its stages give in that order,
  each stage needing the one before; and `scip.VERSION`. An index stage runs the
  indexer only as the definition's `inputs.indexer` and `inputs.root` say.
- **The context** is the graph context the lockfile readers share (above), over
  the files and which refers to which, after a stage that gives
  `scip.GUARANTEES.GRAPH_DRAWN`. What the index says of a reference
  (`references`, `symbolCount`, `symbols`) stays as it says it, and only the
  index draws a `references` relationship.

```python
load("@projections/scip", "scip")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scip.defaults(options).after(scip.GRAPH, stage("acme/owners", owners, needs = [scip.GUARANTEES.GRAPH_DRAWN]))

def owners(context):
    for file in context.entities(kind = "file"):
        if file["label"].startswith("src/"):
            context.value(file["id"], "owner", "web")
```

## Code statistics

`code-statistics` offers its own, as `@projections/code-counts`:
`"extractor": {"builtin": "code-statistics", "script": "<path>.star"}`. Its
`options` are the inputs the files stage reads (`include`, `exclude`,
`defaultExcludes`, `languages` and `tests`), as the definition gives them.

- **`load("@projections/code-counts", "counts")`** gives
  `counts.defaults(options)`; the stage names `counts.FILES`, `counts.COUNTS`,
  `counts.LANGUAGES` and `counts.ENTITIES`; a factory for each
  (`counts.files(include = None, exclude = None, default_excludes = None, languages = None, tests = None)`,
  `counts.counts()`, `counts.languages()`, `counts.entities()`); its guarantees,
  `counts.GUARANTEES.FILES_SELECTED`, `FILES_COUNTED`, `LANGUAGES_ADDED_UP`
  (checked: every counted file's language is added up) and `ENTITIES_DRAWN`
  (checked: every language is drawn), which its stages give in that order, each
  stage needing the one before; and `counts.VERSION`. The files stage's factory
  reads its options as the definition's inputs of the same names, and selects
  only among the files the built-in reads.
- **The context** is its own, and what it can do depends on where the stage
  runs: after `COUNTS` means after a stage that gives
  `counts.GUARANTEES.FILES_COUNTED`, and so on. Each read returns copies:

| Method                         | Where the stage runs                 | What it does                                                                                                                                           |
| ------------------------------ | ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `files()`                      | after `FILES`                        | The files to count, in path order: `path`, `language` and `test`.                                                                                      |
| `counted()`                    | after `COUNTS`                       | Each file counted: `path`, the `language` it counts toward, `test`, `code`, `comment`, `blank`, `lines`, `bytes`.                                      |
| `languages()`                  | after `LANGUAGES`                    | Each language's counts, as its entity draws them, with the values stages gave it (`data`).                                                             |
| `remove(path)`                 | after `FILES`, before `LANGUAGES`    | Leaves out a file: it isn't counted, or added up.                                                                                                      |
| `classify(path, test = ...)`   | after `FILES`, before `LANGUAGES`    | Classifies a file as a test or not.                                                                                                                    |
| `group(path, language)`        | after `COUNTS`, before `LANGUAGES`   | Counts a file toward a group of its own, such as `"Generated Go"`, drawn as a language.                                                                |
| `value(language, name, value)` | after `LANGUAGES`, before `ENTITIES` | Sets one of a language's values: a string, number, bool or `None`. What its entity draws from the counts (`code`, `files`, …) isn't a script's to set. |
| `warn(message, at = None)`     | anywhere                             | Reports a warning, at the file `at` names, else at the script's line.                                                                                  |

A method that changes what a later stage of the built-in reads fails once that
stage has run, and says where to put the stage instead.

```python
load("@projections/code-counts", "counts")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return counts.defaults(options).after(counts.COUNTS, stage("acme/generated", generated))

def generated(context):
    for file in context.counted():
        if ".gen." in file["path"]:
            context.group(file["path"], "Generated " + file["language"])
```

## Repository map

`repository-map` offers the same, as `@projections/repository-layout`:
`"extractor": {"builtin": "repository-map", "script": "<path>.star"}`. Its
`options` are `include`, `exclude` and `lines`, as the definition gives them.

- **`load("@projections/repository-layout", "layout")`** gives
  `layout.defaults(options)`; the stage names `layout.FILES`, `layout.LINES` and
  `layout.TREE`; a factory for each
  (`layout.files(include = None, exclude = None)`,
  `layout.lines(count = False)`, `layout.tree()`); and `layout.VERSION`. The
  factories read their options as the definition's inputs of the same names, and
  the entity limit is always the definition's.
- **The context** is the graph context the lockfile readers share (above), over
  the directories and files, after `layout.TREE`. What the revision's files say
  of each (`path`, `size`, `lines`) stays as they say it, and only the tree
  stage draws a `contains` relationship. Removing a directory removes everything
  in it.

```python
load("@projections/repository-layout", "layout")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return layout.defaults(options).after(layout.TREE, stage("acme/generated", generated))

def generated(context):
    for directory in context.entities(kind = "directory"):
        # One inside another generated directory went with it.
        if directory["label"] == "generated" and context.entity(directory["id"]):
            context.remove(directory["id"])
```

## Command output

`command-output` offers its own, as `@projections/command-results`:
`"extractor": {"builtin": "command-output", "script": "<path>.star"}`. Its
`options` are the definition's `commands`. A script only shapes what the
built-in's run stage captured: it never runs a command. Its commands stage runs
only the commands the definition names, as the definition names them, so the CLI
checks each program and keys its cache by them; a script that gives
`results.defaults` other commands fails before anything runs.

- **`load("@projections/command-results", "results")`** gives
  `results.defaults(options)`; the stage names `results.COMMANDS`, `results.RUN`
  and `results.ENTITIES`; a factory for each (`results.commands()`,
  `results.run()`, `results.entities()`); its guarantees,
  `results.GUARANTEES.COMMANDS_READ`, `OUTPUTS_CAPTURED` (checked: every command
  has an output, so a stage in place of the run stage can't pass for it) and
  `OUTPUTS_DRAWN` (checked: every output is drawn); and `results.VERSION`.
- **The context** is its own, over what each command printed, after a stage that
  gives `results.GUARANTEES.OUTPUTS_CAPTURED`. Each read returns copies:

| Method                   | Where the stage runs           | What it does                                                                                                                 |
| ------------------------ | ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------- |
| `outputs()`              | after `RUN`                    | Each output, in the order the definition names its command: `id`, `label`, `presentation`, `text`, `data`.                   |
| `output(id)`             | after `RUN`                    | One output, or `None`.                                                                                                       |
| `text(id, text)`         | after `RUN`, before `ENTITIES` | Replaces an output's text, checked as a command's own output is: at most 256 KiB, without control characters.                |
| `value(id, name, value)` | after `RUN`, before `ENTITIES` | Sets one of an output's values: a string, number, bool or `None`. Its `text` and `presentation` aren't values a script sets. |
| `remove(id)`             | after `RUN`, before `ENTITIES` | Leaves an output out.                                                                                                        |
| `warn(message)`          | after `RUN`                    | Reports a warning at the script's line.                                                                                      |

```python
load("@projections/command-results", "results")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return results.defaults(options).after(results.RUN, stage("acme/steady", steady))

def steady(context):
    for output in context.outputs():
        lines = [line for line in output["text"].split("\n") if not line.startswith("Generated at ")]
        context.text(output["id"], "\n".join(lines))
```

## Renderer scenarios

`renderer-scenarios` offers the same, as `@projections/scenario-catalog`:
`"extractor": {"builtin": "renderer-scenarios", "script": "<path>.star"}`. Its
`options` are `include` and `exclude`, as the definition gives them. The CLI
runs a script as the built-in, so scenarios with a before and after keep their
comparisons.

- **`load("@projections/scenario-catalog", "scenarios")`** gives
  `scenarios.defaults(options)`; the stage names `scenarios.FILES`,
  `scenarios.DOCUMENTS` and `scenarios.ENTITIES`; a factory for each
  (`scenarios.files(include = None, exclude = None)`, `scenarios.documents()`,
  `scenarios.entities()`); and `scenarios.VERSION`. The files stage's factory
  reads its options as the definition's inputs of the same names.
- **The context** is the graph context the lockfile readers share (above), over
  the documents (`kind = "scenarios"`) and their scenarios
  (`kind = "scenario"`), after `scenarios.ENTITIES`. What the documents say of
  each (a scenario's `renderer`, `group`, `description`, `extraction`,
  `comparison` and the rest) stays as they say it, and only the entities stage
  draws a `contains` relationship. Removing a document removes its scenarios.

```python
load("@projections/scenario-catalog", "scenarios")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scenarios.defaults(options).after(scenarios.ENTITIES, stage("acme/drafts", drafts))

def drafts(context):
    for scenario in context.entities(kind = "scenario"):
        if scenario["label"].startswith("Draft: "):
            context.remove(scenario["id"])
```
