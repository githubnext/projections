# Customize a built-in with a Starlark script

> **Experimental.** Starlark scripts are an experiment
> ([decision 0120](../../.decisions/0120-every-built-in-can-be-customized.md)),
> offered by the built-ins whose sections follow. What a script can call may
> change in any release; the changelog says when it does.

Some built-in extractors read formats that belong to no programming language:
OpenAPI documents, Kubernetes manifests, SQL DDL, GraphQL SDL, Terraform
configuration and GitHub Actions workflows. They're bundled with the CLI, in
Rust. Until now, a team that wanted its own conventions on top of one (leave out
internal operations, name the team that owns each one) had to write a custom
extractor in Rust: a toolchain and a build for a few lines of house rules.

A **Starlark script** does the same in a few lines the CLI runs itself.
[Starlark](https://github.com/bazelbuild/starlark/blob/master/spec.md) is the
small, deterministic dialect of Python that Bazel and Buck2 use for their build
files. A script composes the built-in's pipeline exactly as a custom extractor
in Rust or TypeScript does: it starts from the built-in's `defaults(options)`
and puts stages of its own `before` or `after` one of the built-in's, `replace`s
one or leaves one out (`without`), by the built-in's stage names
([named stages](../../.decisions/0019-extractors-are-stage-pipelines.md)).

## A script

The worked example,
[`examples/extractors/openapi-house-rules`](../../examples/extractors/openapi-house-rules/README.md),
leaves out internal operations, names the team that owns each operation and
warns about a `DELETE` anyone may call:

```python
load("@projections/openapi", "openapi")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    rules = house_rules(include_internal = inputs.get("includeInternal", False))
    return openapi.defaults(options).after(openapi.OPERATIONS, rules)

def house_rules(include_internal):
    def run(context):
        for operation in context.declarations(kind = "operation"):
            if not include_internal and context.object(operation["id"]).get("x-internal") == True:
                context.remove(operation["id"])
    return stage("acme/house-rules", run)
```

The definition names the built-in and the script, a path relative to the
definition's project:

```json
{
  "id": "public-api",
  "title": "Public API",
  "extractor": {"builtin": "openapi-spec", "script": ".github/projections/public-api/extract.star"},
  "renderer": "api",
  "inputs": {"document": "openapi.yaml", "includeInternal": false}
}
```

`inputs` holds the built-in's own inputs, checked as usual, and any the script
reads for its own settings (`includeInternal` here), passed through untouched.

A script runs only with **`--trust`**, like any custom extractor. It's code from
the repository, and the evaluator isn't a security boundary: its maintainers say
it shouldn't be considered secure against malicious code, and its memory
management uses `unsafe` Rust. Running scripts in a sandbox the operating system
enforces is what would let them run without `--trust`
([0053](../../.decisions/0053-a-definition-names-its-script-and-built-in.md)).

Otherwise the CLI treats a scripted definition as its built-in:
`projections doctor` checks the programs the built-in runs with the definition's
inputs, and the network it reaches with them is declared and gated (`--offline`,
`--remote`) as the built-in's is. One difference: the files the built-in's
inputs name don't limit what a script's stages read, so the built-in's inferred
scope doesn't apply: the definition's own `execution.scope` scopes it, else, in
a nested project, the project's directory, as for any definition; sweeps don't
take the built-in's relevance hints for it (give it `relevance` of its own); and
`projections doctor` doesn't check the version of a lockfile the inputs name,
since the script may read another.

## What a script has

- **`pipeline(options, inputs)`**, which the script defines, returns the
  pipeline. `options` are the built-in's own options as it read them (for
  `openapi-spec`, `document` and `extensions`), and `inputs` all of the
  definition's inputs.
- **`load("@projections/openapi", "openapi")`** gives the built-in's module:
  - `openapi.defaults(options)`, the built-in's pipeline.
  - The stage names: `openapi.EXTENSIONS`, `openapi.OPERATIONS`,
    `openapi.SHARED`, `openapi.SCHEMAS` and `openapi.SECURITY`
    (`"openapi-spec/operations"` and so on).
  - A factory for each stage: `openapi.extensions(patterns)`,
    `openapi.operations()`, `openapi.shared()`, `openapi.schemas()` and
    `openapi.security()`, to rebuild one with other options:
    `openapi.defaults(options).replace(openapi.EXTENSIONS, openapi.extensions(["x-acme-*"]))`.
  - `openapi.VERSION`, the version of this module (`0` while it's experimental).
    `load("@projections/openapi@0", "openapi")` fails before the script runs
    when the CLI's is another.
- **`load("@projections/sdk/extractor", "stage")`** gives `stage(name, run)`: a
  stage named `name` (stable and namespaced, such as `"acme/house-rules"`) that
  calls `run(context)`.
- **A pipeline** has `before(name, *stages)`, `after(name, *stages)`,
  `replace(name, stage)`, `without(name)` and `names()`. Naming a stage the
  pipeline doesn't have, or adding a second stage with a name it has, fails
  where the script calls it, listing the stages it has.

### The context

A stage's `run(context)` reads and changes what the built-in's stages share.
What it reads are plain dicts and lists, copies: changing one changes nothing
until the script writes it back through a method.

| Method                            | What it does                                                                                                                                                                                                                 |
| --------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `declarations(kind = None)`       | The declarations read so far, in order, each an `api/v0` entity (`id`, `kind`, `label`, `data`, `evidence`). With `kind`, only those of it: `operation`, `webhook`, `type`, `member`, …                                      |
| `declaration(id)`                 | One declaration, or `None`.                                                                                                                                                                                                  |
| `object(id)`                      | The object of the document a declaration was read from (an operation, a parameter, a schema), where a convention such as `x-internal` is written; `{}` for one without its own.                                              |
| `remove(id)`                      | Removes a declaration, the members it contains and every relationship to them, so nothing is left pointing at it.                                                                                                            |
| `attribute(id, name, value)`      | Adds an attribute to a declaration, where the built-in writes the `x-` extensions it keeps.                                                                                                                                  |
| `add(entity, evidence_from = [])` | Adds a declaration: a dict with at least `id`, `kind` and `label`. Use an ID prefix of your own (`team:`). Its evidence is that of the declarations `evidence_from` names, then the script's line; its confidence `derived`. |
| `relate(kind, source, target)`    | Relates two declarations, such as `"contains"`.                                                                                                                                                                              |
| `warn(message, at = None)`        | Reports one of the extraction's warnings, at the declaration `at` names (where the document declares it), else at the script's line.                                                                                         |

An operation's or webhook's dict also has `security`: what it requires, as
OpenAPI writes it (its own `security`, else the document's). It's a list of
alternatives, each a dict from a scheme's name to its scopes, such as
`[{"petstore_auth": ["read:pets"]}]`; `{}` is an alternative anyone meets, `[]`
requires nothing, and `None` means the document declares no security. It isn't
part of the extraction, where the `security` attribute says the same as text.

A method given an ID no declaration has fails, so a misspelled ID can't pass
silently.

What a script adds never takes an ID the built-in gives what it draws
(`operation:`, `schema:` and the like), in this revision or another, as its own
ID or in `previousIds`: a comparison would match it to what the built-in drew.
That fails at the script's line, as does an ID another item has.

What a script writes is JSON: `None`, bools, `int`s of any size, finite
`float`s, strings, lists and dicts with string keys, nested at most 48 deep. An
added declaration's `data` is a dict. Anything else, such as a `struct`,
`float("inf")` or a list that contains itself, fails at the script's line rather
than being written differently. An ID is never shared: `add` and `relate` fail
on one a declaration or relationship already has.

## Kubernetes manifests

`kubernetes-resources` offers the same, as `@projections/kubernetes`:
`"extractor": {"builtin": "kubernetes-resources", "script": "<path>.star"}`. Its
`options` are `paths`, `exclude`, `renderedManifestsPath`, `namespace` and
`helm`, as the built-in read them.

- **`load("@projections/kubernetes", "kubernetes")`** gives
  `kubernetes.defaults(options)`; the stage names `kubernetes.NAMESPACES`,
  `kubernetes.NETWORKING`, `kubernetes.WORKLOADS`, `kubernetes.SCALING` and
  `kubernetes.ACCESS` (`"kubernetes-resources/workloads"` and so on); a factory
  for each (`kubernetes.workloads()`, …); and `kubernetes.VERSION`.
- **The context** reads and changes the resources:

| Method                            | What it does                                                                                                                                                                                                                                        |
| --------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `resources(type = None)`          | The resources read so far, in order, each an `architecture/v0` entity. With `type`, only those of it, as their `data["type"]` says: `apps/Deployment`, `Service`, `networking.k8s.io/Ingress`, …                                                    |
| `resource(id)`                    | One resource, or `None`.                                                                                                                                                                                                                            |
| `object(id)`                      | The object of the manifest a resource was read from, where a convention such as an owner label is written; `{}` for a namespace no manifest declares. A Secret's values, and its `last-applied-configuration` annotation, read `(sensitive value)`. |
| `remove(id)`                      | Removes a resource, what it contains when it's a namespace, and every relationship to them.                                                                                                                                                         |
| `value(id, name, value)`          | Sets one of a resource's values (`data["values"][name]`), where the built-in writes the object's fields: a string, number, bool or `None`.                                                                                                          |
| `add(entity, evidence_from = [])` | Adds a resource: a dict with at least `id`, `kind` and `label`, as for OpenAPI.                                                                                                                                                                     |
| `refer(source, target, field)`    | Refers one resource to another through a field, as the built-in's stages do: references between two resources are one `references` relationship that lists their fields.                                                                            |
| `relate(kind, source, target)`    | Relates two resources with any other kind, such as `"contains"`.                                                                                                                                                                                    |
| `warn(message, at = None)`        | Reports a warning, at the resource `at` names (where its manifest declares it), else at the script's line.                                                                                                                                          |

A team's conventions for its cluster, which name each Deployment's team, warn
about a container without a CPU limit and leave out ServiceAccounts:

```python
load("@projections/kubernetes", "kubernetes")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return kubernetes.defaults(options).after(kubernetes.ACCESS, rules(inputs["team"]))

def rules(team):
    def run(context):
        for deployment in context.resources(type = "apps/Deployment"):
            context.value(deployment["id"], "team", team)
            containers = context.object(deployment["id"])["spec"]["template"]["spec"]["containers"]
            for container in containers:
                if "cpu" not in container.get("resources", {}).get("limits", {}):
                    context.warn("{} has no CPU limit".format(container["name"]), at = deployment["id"])
        for account in context.resources(type = "ServiceAccount"):
            context.remove(account["id"])
    return stage("acme/house-rules", run)
```

`kubernetes-resources`'
[`tests/script.rs`](../../packages/extractors/kubernetes-resources/tests/script.rs)
runs it on a shop's manifests.

## SQL schemas

`sql-schema` offers the same, as `@projections/sql`:
`"extractor": {"builtin": "sql-schema", "script": "<path>.star"}`. Its `options`
are `schema`, `migrations`, `layout`, `dialect`, `exclude` and `types`, as the
built-in read them.

- **`load("@projections/sql", "sql")`** gives `sql.defaults(options)`; the stage
  names `sql.FILES`, `sql.DIALECT`, `sql.APPLY`, `sql.TYPES` and `sql.TABLES`
  (`"sql-schema/files"` and so on); a factory for each, which takes its inputs
  as named arguments and checks them as the definition's are
  (`sql.files(schema = None, migrations = None, layout = None)`,
  `sql.dialect(name = None)`, `sql.apply(exclude = [])`,
  `sql.types(names = [])`, `sql.tables()`); and `sql.VERSION`.
- **The context** reads the schema the apply stage built and writes to it, so a
  team's stage goes after `sql.APPLY`. The tables stage draws the schema as it
  finds it: a stage after `sql.TABLES` can read it, but changing it there fails.

| Method                                       | What it does                                                                                                                                                                                                                                                           |
| -------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tables()`                                   | The tables and views, in the order they were created, each a dict: `name`, `view`, `comments` (the lines above its `CREATE`), `columns` (each with `name`, `type`, `nullable`, `primaryKey`, `default`, `comments` and `options`), `constraints`, `data` and `origin`. |
| `table(name)`                                | One table or view, or `None`.                                                                                                                                                                                                                                          |
| `foreign_keys()`                             | The foreign keys: `from`, `to`, `columns`, `references`, `name`, `onDelete`, `onUpdate`, `data` and `origin`.                                                                                                                                                          |
| `dialect()`                                  | The dialect the schema is read in: `postgresql`, `mysql`, `sqlite`, `sqlserver` or `oracle`.                                                                                                                                                                           |
| `value(table, name, value, column = None)`   | Sets one of a table's values (its entity's `data[name]`), or with `column` one of that column's: a string, number, bool or `None`. A value the built-in draws from the SQL itself, such as a column's `type`, isn't a script's to set.                                 |
| `remove(table)`                              | Leaves out a table or view, and every foreign key from or to it.                                                                                                                                                                                                       |
| `warn(message, table = None, column = None)` | Reports a warning, at the table's or column's line in its SQL file, else at the script's line.                                                                                                                                                                         |

A team's tags, `-- @owner <team>` above a table and `-- @pii` beside a column,
which the `sql-schema` README writes as a Rust stage too:

```python
load("@projections/sql", "sql")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return sql.defaults(options).after(sql.APPLY, stage("acme/tags", tags))

def tags(context):
    for table in context.tables():
        for comment in table["comments"]:
            if comment.startswith("@owner "):
                context.value(table["name"], "owner", comment[len("@owner "):])
        for column in table["columns"]:
            if "@pii" in column["comments"]:
                context.value(table["name"], "pii", True, column = column["name"])
```

`sql-schema`'s
[`tests/script.rs`](../../packages/extractors/sql-schema/tests/script.rs) checks
that it gives exactly the extraction the Rust stage does.

## GraphQL schemas

`graphql-schema` offers the same, as `@projections/graphql`:
`"extractor": {"builtin": "graphql-schema", "script": "<path>.star"}`. Its
`options` are `paths` and `exclude`, as the built-in read them.

- **`load("@projections/graphql", "graphql")`** gives
  `graphql.defaults(options)`; the stage names `graphql.SCHEMA`, `graphql.TYPES`
  and `graphql.DIRECTIVES` (`"graphql-schema/types"` and so on); a factory for
  each (`graphql.types()`, …); and `graphql.VERSION`.
- **The context** has the methods [OpenAPI's](#the-context) has, except
  `object`: `declarations(kind = None)`, `declaration(id)`, `remove(id)`,
  `attribute(id, name, value)`, `add(entity, evidence_from = [])`,
  `relate(kind, source, target)` and `warn(message, at = None)`. A type's kind
  is `object`, `interface`, `union`, `enum`, `input` or `scalar`; a member's
  `field` or `value`; and the others are `directive` and `schema`.

A GraphQL convention is written in a directive or a description, so each
declaration's dict also has `directives`: those the schema applies to it, in
order, each a dict of its `name` (without `@`) and its `arguments`, from each
argument's name to its value (an enum value as its name, an `Int` of any size
exact). It isn't part of the extraction. A description is the declaration's
`data["description"]`.

The library's conventions, which leave out what's marked `@internal` and name a
type's owner from an `Owner:` line of its description:

```python
load("@projections/graphql", "graphql")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return graphql.defaults(options).after(graphql.DIRECTIVES, stage("acme/conventions", conventions))

def conventions(context):
    for declaration in context.declarations():
        internal = [d for d in declaration["directives"] if d["name"] == "internal"]
        if internal and context.declaration(declaration["id"]):
            context.remove(declaration["id"])
    for declaration in context.declarations():
        for line in declaration["data"].get("description", "").splitlines():
            if line.startswith("Owner: "):
                context.attribute(declaration["id"], "owner", line[len("Owner: "):])
```

Removing a type removes its fields too, so the script checks that a declaration
is still there before removing it. `graphql-schema`'s
[`tests/script.rs`](../../packages/extractors/graphql-schema/tests/script.rs)
checks that it gives exactly the extraction the library's Rust stage does.

## Terraform modules

`terraform-modules` offers the same, as `@projections/terraform`:
`"extractor": {"builtin": "terraform-modules", "script": "<path>.star"}`. Its
`options` are `include` and `exclude`, as the built-in read them.

- **`load("@projections/terraform", "terraform")`** gives
  `terraform.defaults(options)`; the stage names `terraform.FILES`,
  `terraform.CONFIGURATION` and `terraform.GRAPH` (`"terraform-modules/graph"`
  and so on); a factory for each (`terraform.files(include = [], exclude = [])`,
  `terraform.configuration(secrets = [])`, `terraform.graph()`); and
  `terraform.VERSION`.
- **Secrets are data.** The configuration stage replaces a string written out in
  full under a name that holds a secret (`password`, `client_secret`, …) with
  `(sensitive value)`. `terraform.configuration(secrets = ["*_dsn"])` adds the
  names a glob matches, as written, to the built-in's rule. Nothing a script
  writes runs while the files are read.
- **The context** reads the modules and declarations the graph stage draws, so a
  team's stage goes after `terraform.GRAPH`; before it, the context fails.

| Method                               | What it does                                                                                                                                                                                                                                                                                                                        |
| ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `entities(kind = None, type = None)` | The modules and declarations, each an `architecture/v0` entity, its arguments as written in `data["values"]`, secrets already replaced. `kind` is `module` (a module's directory or a module call), `resource`, `data-source`, `variable`, `output` or `local`; `type` a resource's or data source's type, such as `aws_s3_bucket`. |
| `entity(id)`                         | One module or declaration, or `None`.                                                                                                                                                                                                                                                                                               |
| `relationships(kind = None)`         | The relationships drawn, each a dict (`id`, `kind`, `from`, `to`, …). With `kind`, only those of it, such as `contains`.                                                                                                                                                                                                            |
| `remove(id)`                         | Removes a module or declaration, what a module's directory contains, and every relationship to them.                                                                                                                                                                                                                                |
| `value(id, name, value)`             | Sets one of an entity's values (`data[name]`): a string, number, bool or `None`. A value the graph stage draws from the files, such as `type` or `values`, isn't a script's to set.                                                                                                                                                 |
| `add(entity, evidence_from = [])`    | Adds an entity: a dict with at least `id`, `kind` and `label`, as for OpenAPI.                                                                                                                                                                                                                                                      |
| `relate(kind, source, target)`       | Relates two entities with a relationship of `kind`.                                                                                                                                                                                                                                                                                 |
| `warn(message, at = None)`           | Reports a warning, at the declaration `at` names (where its file declares it), else at the script's line.                                                                                                                                                                                                                           |

The `terraform-modules` README's rule, that a name ending in `_dsn` holds a
secret too:

```python
load("@projections/terraform", "terraform")

def pipeline(options, inputs):
    return terraform.defaults(options).replace(terraform.CONFIGURATION, terraform.configuration(secrets = ["*_dsn"]))
```

`terraform-modules`'
[`tests/script.rs`](../../packages/extractors/terraform-modules/tests/script.rs)
checks that it gives exactly the extraction the README's Rust stage does.

## Terraform plans

`terraform-infrastructure` offers the same, as `@projections/plan`:
`"extractor": {"builtin": "terraform-infrastructure", "script": "<path>.star"}`.
Its `options` are `planJsonPath`, or `terraformPath` with `planPath`, or
`terraformPath` with `directory` and `planArguments`, as the built-in read them.

- **`load("@projections/plan", "plan")`** gives `plan.defaults(options)`; the
  stage names `plan.PLAN` and `plan.GRAPH`; a factory for each
  (`plan.plan(path = None, saved = None, terraform = None, directory = None, arguments = None)`,
  `plan.graph()`); and `plan.VERSION`.
- **The context** is the graph context the lockfile readers share (below), over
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
- **The context** is the graph context the lockfile readers share (below), over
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
- **The context** is the graph context the lockfile readers share (below), over
  the policies, probes, selectors, hooks and subjects, after
  `tetragon.POLICIES`, and what the deployment stages after it add (the agent,
  kernels and workloads, and their findings). What the policies say stays as
  they say it. A policy a script removes takes its probes and selectors with it,
  and the later stages leave it out, so the workloads stage relates no workload
  to it. Its [README](../../packages/extractors/tetragon-policies/README.md) has
  an example.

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

## GitHub Actions workflows

`github-actions-jobs` offers the same, as `@projections/github-actions`:
`"extractor": {"builtin": "github-actions-jobs", "script": "<path>.star"}`. Its
`options` are `workflowPath`, as the built-in read it.

- **`load("@projections/github-actions", "actions")`** gives
  `actions.defaults(options)`; the stage names `actions.WORKFLOW`,
  `actions.JOBS` and `actions.GRAPH` (`"github-actions-jobs/jobs"` and so on); a
  factory for each (`actions.workflow(path)`, `actions.jobs()`,
  `actions.graph()`); and `actions.VERSION`.
- **The context** reads the jobs the jobs stage read and changes them before the
  graph stage draws them, so a team's stage goes between `actions.JOBS` and
  `actions.GRAPH`. Before the jobs stage the context fails; after the graph
  stage it reads, and changing a job fails.

| Method                     | What it does                                                                                                                                                                                                                                                               |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `workflow()`               | The workflow: its `path`, `name` (or `None`) and `events`, what starts it, each `{"event": ..., "filters": ...}`.                                                                                                                                                          |
| `jobs()`                   | The jobs, in the order of their IDs, each a dict: `id` (its key under `jobs`), `label`, `needs`, `declaration` (as the workflow writes it, but the values of every `env`, `credentials` and `secrets` mapping read `(sensitive value)`) and `data` (what it's drawn with). |
| `job(id)`                  | One job, or `None`.                                                                                                                                                                                                                                                        |
| `label(id, label)`         | Sets a job's label, as text its author wrote.                                                                                                                                                                                                                              |
| `value(id, name, value)`   | Sets one of a job's values (`data[name]`): a string, number, bool or `None`. What the workflow declares about the job, such as its `runsOn`, isn't a script's to change.                                                                                                   |
| `remove(id)`               | Leaves out a job no other job needs.                                                                                                                                                                                                                                       |
| `warn(message, at = None)` | Reports a warning, at the workflow file when `at` names a job, else at the script's line.                                                                                                                                                                                  |

The `github-actions` library's convention: a job that calls a shared deploy
workflow records the environment it passes, and says what it does in its label:

```python
load("@projections/github-actions", "actions")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return actions.defaults(options).after(actions.JOBS, stage("acme/deploys", deploys))

def deploys(context):
    for job in context.jobs():
        uses = job["declaration"].get("uses", "")
        environment = job["declaration"].get("with", {}).get("environment")
        if uses.startswith("shop/platform/.github/workflows/deploy.yml@") and environment:
            context.label(job["id"], "Deploy to " + environment)
            context.value(job["id"], "environment", environment)
```

`github-actions-jobs`'
[`tests/script.rs`](../../packages/extractors/github-actions-jobs/tests/script.rs)
checks that it gives exactly the extraction the same stage in Rust does.

## What a script can't do

A script is deterministic: the same script, inputs and revision give the same
extraction on every machine, so its extractions are cached like the built-in's.

- **No files, network, processes, clock, randomness or environment.** It loads
  only the bundled modules above, and has no `print`. It reads the revision only
  through the context.
- **No tool its definition doesn't run.** A stage that runs a tool (such as
  `cargo metadata`) runs it only as the definition's own inputs say, because the
  CLI checks the program, declares and gates its network and keys the cache by
  them before the script runs. A factory that would run it otherwise fails
  before anything runs; one that reads a saved file instead is fine.
- **Bounded.** A script has an execution budget (ten million steps, each a
  function call or loop iteration) across its whole run, and a call depth of
  100, and it runs in the built-in's own process under its memory ceiling and
  timeout. A script that runs past them fails its extraction, the same way on
  every machine.
- **Standard Starlark.** No `while`, no classes, no `try`; strings aren't
  iterable (use `.elems()`). Type annotations and keyword-only arguments are
  allowed, and `struct`, `json` and `set` are there besides the standard
  library.

## When it fails

A script's failure is the extraction's, with its first diagnostic at the
script's line and column and a code that says what kind it is:

| Code              | When                                                                                   |
| ----------------- | -------------------------------------------------------------------------------------- |
| `script/syntax`   | It doesn't parse.                                                                      |
| `script/load`     | It loads a module the CLI doesn't bundle, or a version of one it doesn't have.         |
| `script/pipeline` | It defines no `pipeline`, returns something else, or names a stage the pipeline lacks. |
| `script/runtime`  | It fails while it runs: a missing key, a wrong type, a misspelled name, `fail()`.      |
| `script/limit`    | It ran past its budget or call depth.                                                  |

The script is checked when it loads, before anything runs: a misspelled name of
a module it loads (`openapi.defualts`) fails there, even in a function no stage
calls yet. A misspelled key of a declaration (`operation["data"]["verb"]`) fails
when the stage reads it. `projections check -p <id> --trust` runs the
projection's extraction, so it shows either before CI does.

## Where it fits

- **Options first.** If the built-in has an input for what you want (for
  `openapi-spec`, `extensions` keeps `x-` extensions as attributes), use it.
- **A script** when a convention needs code: a loop, a lookup table, a decision
  across declarations.
- **A custom extractor** when a script isn't enough, in Rust on the
  [`openapi`](../../packages/extractors/openapi/README.md) library, or in any
  language if you read the document yourself.

A single expression in an option (a predicate, a value) is CEL's job where an
extractor offers it; anything that needs a stage is code
([0039](../../.decisions/0039-cel-and-starlark-boundary.md)). The
[proposal](../design/proposals/embedded-transform-language.md) explains why
Starlark, and what's still open.
